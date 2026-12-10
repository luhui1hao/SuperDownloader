use crate::error::CoreError;
use crate::extractor::{ExtractContext, ExtractFuture, SiteExtractor};
use crate::model::{MediaCollection, MediaItem, MediaKind, MediaStream};
use crate::transfer::build_http_client;
use serde_json::Value;
use std::collections::HashMap;
use url::Url;

const KUAISHOU_UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_6 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.6 Mobile/15E148 Safari/604.1";

pub struct KuaishouExtractor;

pub fn is_kuaishou_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    host == "kuaishou.com"
        || host.ends_with(".kuaishou.com")
        || host == "gifshow.com"
        || host.ends_with(".gifshow.com")
        || host == "chenzhongtech.com"
        || host.ends_with(".chenzhongtech.com")
}

impl SiteExtractor for KuaishouExtractor {
    fn name(&self) -> &'static str {
        "kuaishou"
    }

    fn can_handle(&self, url: &str) -> bool {
        is_kuaishou_url(url)
    }

    fn extract<'a>(&'a self, url: &'a str, ctx: &'a ExtractContext) -> ExtractFuture<'a> {
        Box::pin(async move {
            let client = build_http_client(&ctx.proxy, KUAISHOU_UA)?;
            let cookies = ctx.resolve_cookies(url).await;
            let mut req = client
                .get(url)
                .header("Referer", "https://www.kuaishou.com/");
            if let Some(cookie) = cookies.as_deref() {
                req = req.header("Cookie", cookie);
            }
            let resp = req
                .send()
                .await
                .map_err(|e| CoreError::Network(format!("Kuaishou request failed: {e}")))?;
            let final_url = resp.url().to_string();
            let html = resp
                .text()
                .await
                .map_err(|e| CoreError::Network(format!("Failed reading Kuaishou HTML: {e}")))?;
            parse_kuaishou_html(&html, &final_url)
        })
    }
}

pub fn parse_kuaishou_html(html: &str, webpage_url: &str) -> Result<MediaCollection, CoreError> {
    for marker in [
        "window.INIT_STATE =",
        "window.INIT_STATE=",
        "window.__APOLLO_STATE__ =",
        "window.__APOLLO_STATE__=",
        "window.pageData =",
        "window.pageData=",
    ] {
        if let Some(json_slice) = extract_assigned_json(html, marker) {
            if let Ok(json) = serde_json::from_str::<Value>(json_slice) {
                if let Some(photo) = find_kuaishou_photo(&json) {
                    return parse_kuaishou_photo(photo, webpage_url);
                }
            }
        }
    }

    Err(CoreError::Parse(
        "未在快手页面中解析到视频或图集数据".to_string(),
    ))
}

pub fn parse_kuaishou_photo(photo: &Value, webpage_url: &str) -> Result<MediaCollection, CoreError> {
    let id = photo
        .get("id")
        .or_else(|| photo.get("photoId"))
        .and_then(Value::as_str)
        .unwrap_or("kuaishou")
        .to_string();
    let caption = photo
        .get("caption")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let title = caption
        .clone()
        .map(|s| s.chars().take(60).collect())
        .unwrap_or_else(|| format!("快手 {id}"));
    let author = photo
        .get("userName")
        .or_else(|| photo.pointer("/author/name"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let thumb = photo
        .get("coverUrl")
        .or_else(|| photo.pointer("/coverUrls/0/url"))
        .and_then(Value::as_str)
        .map(str::to_string);

    let mut headers = HashMap::new();
    headers.insert("Referer".to_string(), "https://www.kuaishou.com/".to_string());
    headers.insert("User-Agent".to_string(), KUAISHOU_UA.to_string());

    let mut items = Vec::new();

    // 1. Photo atlas
    if let Some(atlas) = photo.pointer("/ext_params/atlas").or_else(|| photo.get("atlas")) {
        let cdn = atlas
            .pointer("/cdn/0")
            .and_then(Value::as_str)
            .unwrap_or("tx2.a.kwimgs.com");
        if let Some(list) = atlas.get("list").and_then(Value::as_array) {
            for rel in list.iter().filter_map(Value::as_str) {
                let full_url = if rel.starts_with("http") {
                    rel.to_string()
                } else {
                    format!("https://{cdn}{rel}")
                };
                items.push(MediaItem {
                    index: (items.len() + 1) as u32,
                    kind: MediaKind::Image,
                    thumbnail: Some(full_url.clone()),
                    live_photo_video_url: None,
                    streams: vec![MediaStream {
                        id: format!("ks-img-{}", items.len() + 1),
                        url: full_url,
                        audio_url: None,
                        ext: "webp".to_string(),
                        width: None,
                        height: None,
                        fps: None,
                        filesize: None,
                        duration: None,
                        bitrate: None,
                        label: Some("原图".to_string()),
                        vcodec: None,
                        acodec: None,
                        is_hls: false,
                        http_headers: headers.clone(),
                    }],
                });
            }
        }
    }

    // 2. Video
    if items.is_empty() {
        let mut streams = Vec::new();
        if let Some(reps) = photo
            .pointer("/videoResource/h264/adaptationSet/0/representation")
            .and_then(Value::as_array)
        {
            for (i, rep) in reps.iter().enumerate() {
                let Some(url) = rep.get("url").and_then(Value::as_str) else {
                    continue;
                };
                let w = rep.get("width").and_then(Value::as_u64).map(|v| v as u32);
                let h = rep.get("height").and_then(Value::as_u64).map(|v| v as u32);
                streams.push(MediaStream {
                    id: format!("ks-rep-{i}"),
                    url: url.to_string(),
                    audio_url: None,
                    ext: "mp4".to_string(),
                    width: w,
                    height: h,
                    fps: None,
                    filesize: rep.get("fileSize").and_then(Value::as_u64),
                    duration: photo.get("duration").and_then(Value::as_f64).map(|ms| ms / 1000.0),
                    bitrate: rep.get("avgBitrate").and_then(Value::as_f64).map(|b| b / 1000.0),
                    label: rep
                        .get("qualityLabel")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .or_else(|| h.map(|v| format!("{v}p"))),
                    vcodec: Some("h264".to_string()),
                    acodec: Some("aac".to_string()),
                    is_hls: false,
                    http_headers: headers.clone(),
                });
            }
        }
        if streams.is_empty() {
            if let Some(url) = photo
                .get("photoUrl")
                .or_else(|| photo.pointer("/mainMvUrls/0/url"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                streams.push(MediaStream {
                    id: "ks-main".to_string(),
                    url: url.to_string(),
                    audio_url: None,
                    ext: "mp4".to_string(),
                    width: photo.get("width").and_then(Value::as_u64).map(|v| v as u32),
                    height: photo.get("height").and_then(Value::as_u64).map(|v| v as u32),
                    fps: None,
                    filesize: None,
                    duration: photo.get("duration").and_then(Value::as_f64).map(|ms| ms / 1000.0),
                    bitrate: None,
                    label: Some("高清视频".to_string()),
                    vcodec: Some("h264".to_string()),
                    acodec: Some("aac".to_string()),
                    is_hls: false,
                    http_headers: headers.clone(),
                });
            }
        }
        if !streams.is_empty() {
            items.push(MediaItem {
                index: 1,
                kind: MediaKind::Video,
                thumbnail: thumb.clone(),
                live_photo_video_url: None,
                streams,
            });
        }
    }

    if items.is_empty() {
        return Err(CoreError::Parse("快手作品中未发现可下载媒体".to_string()));
    }

    Ok(MediaCollection {
        id,
        platform: "kuaishou".to_string(),
        title,
        author,
        webpage_url: webpage_url.to_string(),
        thumbnail: thumb.or_else(|| items.first().and_then(|i| i.thumbnail.clone())),
        current_index: None,
        items,
        description: caption,
        ..Default::default()
    })
}

fn find_kuaishou_photo(value: &Value) -> Option<&Value> {
    match value {
        Value::Object(map) => {
            if map.contains_key("photoUrl")
                || map.contains_key("mainMvUrls")
                || map.contains_key("videoResource")
                || map.contains_key("atlas")
            {
                return Some(value);
            }
            for child in map.values() {
                if let Some(found) = find_kuaishou_photo(child) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => {
            for child in arr {
                if let Some(found) = find_kuaishou_photo(child) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn extract_assigned_json<'a>(html: &'a str, marker: &str) -> Option<&'a str> {
    let pos = html.find(marker)?;
    let rest = html[pos + marker.len()..].trim_start();
    if !rest.starts_with('{') {
        return None;
    }
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escape = false;
    for (idx, ch) in rest.char_indices() {
        if in_string {
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&rest[..=idx]);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_kuaishou_apollo_state_video() {
        let html = r#"<script>window.__APOLLO_STATE__ = {"defaultClient":{"VisionVideoDetailPhoto:3xabc":{"id":"3xabc","caption":"快手测试视频","userName":"快手达人","coverUrl":"https://p1.a.kwimgs.com/c.jpg","photoUrl":"https://v2.a.kwimgs.com/v.mp4","duration":12000}}};</script>"#;
        let col = parse_kuaishou_html(html, "https://www.kuaishou.com/short-video/3xabc").unwrap();
        assert_eq!(col.platform, "kuaishou");
        assert_eq!(col.author.as_deref(), Some("快手达人"));
        assert_eq!(col.items[0].kind, MediaKind::Video);
        assert_eq!(col.items[0].streams[0].url, "https://v2.a.kwimgs.com/v.mp4");
    }
}
