use crate::error::CoreError;
use crate::extractor::{ExtractContext, ExtractFuture, SiteExtractor};
use crate::model::{MediaCollection, MediaItem, MediaKind, MediaStream};
use crate::transfer::build_http_client;
use serde_json::Value;
use std::collections::HashMap;
use url::Url;

const TIKTOK_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub struct TikTokExtractor;

pub fn is_tiktok_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    host == "tiktok.com" || host.ends_with(".tiktok.com")
}

impl SiteExtractor for TikTokExtractor {
    fn name(&self) -> &'static str {
        "tiktok"
    }

    fn can_handle(&self, url: &str) -> bool {
        is_tiktok_url(url)
    }

    fn extract<'a>(&'a self, url: &'a str, ctx: &'a ExtractContext) -> ExtractFuture<'a> {
        Box::pin(async move {
            let client = build_http_client(&ctx.proxy, TIKTOK_UA)?;
            let cookies = match ctx.resolve_cookies(url).await {
                Some(c) if !c.trim().is_empty() => Some(c),
                _ => ctx.resolve_cookies("https://www.tiktok.com/").await,
            };

            let mut req = client
                .get(url)
                .header("Accept", "text/html,application/xhtml+xml")
                .header("Referer", "https://www.tiktok.com/");
            if let Some(cookie) = cookies.as_deref() {
                req = req.header("Cookie", cookie);
            }
            let resp = req
                .send()
                .await
                .map_err(|e| CoreError::Network(format!("TikTok request failed: {e}")))?;
            let final_url = resp.url().to_string();
            let html = resp
                .text()
                .await
                .map_err(|e| CoreError::Network(format!("Failed reading TikTok HTML: {e}")))?;

            parse_tiktok_html(&html, &final_url)
        })
    }
}

pub fn parse_tiktok_html(html: &str, webpage_url: &str) -> Result<MediaCollection, CoreError> {
    if let Some(json_str) = extract_script_by_id(html, "__UNIVERSAL_DATA_FOR_REHYDRATION__")
        .or_else(|| extract_script_by_id(html, "SIGI_STATE"))
    {
        if let Ok(json) = serde_json::from_str::<Value>(json_str) {
            if let Some(item_struct) = find_item_struct(&json) {
                return parse_tiktok_item_struct(item_struct, webpage_url);
            }
        }
    }
    Err(CoreError::Parse(
        "未能从 TikTok 页面解析到视频或图文数据".to_string(),
    ))
}

pub fn parse_tiktok_item_struct(
    item: &Value,
    webpage_url: &str,
) -> Result<MediaCollection, CoreError> {
    let id = item
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("tiktok")
        .to_string();
    let desc = item
        .get("desc")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let title = desc
        .clone()
        .map(|s| s.chars().take(60).collect())
        .unwrap_or_else(|| format!("TikTok {id}"));
    let author = item
        .pointer("/author/uniqueId")
        .or_else(|| item.pointer("/author/nickname"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let author_url = item
        .pointer("/author/uniqueId")
        .and_then(Value::as_str)
        .map(|u| format!("https://www.tiktok.com/@{u}"));
    let published_at = item
        .get("createTime")
        .and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string())));

    let mut headers = HashMap::new();
    headers.insert("Referer".to_string(), "https://www.tiktok.com/".to_string());
    headers.insert("User-Agent".to_string(), TIKTOK_UA.to_string());

    let mut items = Vec::new();

    // 1. Photo slideshow (imagePost)
    if let Some(images) = item.pointer("/imagePost/images").and_then(Value::as_array) {
        for img in images {
            let Some(img_url) = img
                .pointer("/imageURL/urlList/0")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let width = img.get("imageWidth").and_then(Value::as_u64).map(|v| v as u32);
            let height = img.get("imageHeight").and_then(Value::as_u64).map(|v| v as u32);
            items.push(MediaItem {
                index: (items.len() + 1) as u32,
                kind: MediaKind::Image,
                thumbnail: Some(img_url.to_string()),
                live_photo_video_url: None,
                streams: vec![MediaStream {
                    id: format!("tiktok-img-{}", items.len() + 1),
                    url: img_url.to_string(),
                    audio_url: None,
                    ext: if img_url.contains(".webp") { "webp" } else { "jpg" }.to_string(),
                    width,
                    height,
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

    // 2. Video streams (watermark-free playAddr preferred)
    if items.is_empty() {
        if let Some(video) = item.get("video") {
            let thumb = video
                .get("originCover")
                .or_else(|| video.get("cover"))
                .and_then(Value::as_str)
                .map(str::to_string);
            let duration = video.get("duration").and_then(Value::as_f64);
            let width = video.get("width").and_then(Value::as_u64).map(|v| v as u32);
            let height = video.get("height").and_then(Value::as_u64).map(|v| v as u32);

            let mut streams = Vec::new();
            if let Some(bitrates) = video.get("bitrateInfo").and_then(Value::as_array) {
                for (idx, br) in bitrates.iter().enumerate() {
                    let Some(play_url) = br
                        .pointer("/PlayAddr/UrlList/0")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                    else {
                        continue;
                    };
                    let bw = br.get("Bitrate").and_then(Value::as_f64).map(|b| b / 1000.0);
                    let w = br.pointer("/PlayAddr/Width").and_then(Value::as_u64).map(|v| v as u32).or(width);
                    let h = br.pointer("/PlayAddr/Height").and_then(Value::as_u64).map(|v| v as u32).or(height);
                    let gear = br.get("GearName").and_then(Value::as_str).unwrap_or("HD");
                    streams.push(MediaStream {
                        id: format!("tiktok-br-{idx}"),
                        url: play_url.to_string(),
                        audio_url: None,
                        ext: "mp4".to_string(),
                        width: w,
                        height: h,
                        fps: None,
                        filesize: br
                            .pointer("/PlayAddr/DataSize")
                            .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))),
                        duration,
                        bitrate: bw,
                        label: Some(format!("{gear} (无水印)")),
                        vcodec: Some("h264".to_string()),
                        acodec: Some("aac".to_string()),
                        is_hls: false,
                        http_headers: headers.clone(),
                    });
                }
            }
            if streams.is_empty() {
                if let Some(play_addr) = video
                    .get("playAddr")
                    .or_else(|| video.get("downloadAddr"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    streams.push(MediaStream {
                        id: "tiktok-play".to_string(),
                        url: play_addr.to_string(),
                        audio_url: None,
                        ext: "mp4".to_string(),
                        width,
                        height,
                        fps: None,
                        filesize: None,
                        duration,
                        bitrate: None,
                        label: Some("无水印视频".to_string()),
                        vcodec: Some("h264".to_string()),
                        acodec: Some("aac".to_string()),
                        is_hls: false,
                        http_headers: headers.clone(),
                    });
                }
            }
            streams.sort_by(|a, b| {
                b.bitrate
                    .unwrap_or(0.0)
                    .partial_cmp(&a.bitrate.unwrap_or(0.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            if !streams.is_empty() {
                items.push(MediaItem {
                    index: 1,
                    kind: MediaKind::Video,
                    thumbnail: thumb,
                    live_photo_video_url: None,
                    streams,
                });
            }
        }
    }

    // 3. Background music track (pure audio)
    if let Some(music_url) = item
        .pointer("/music/playUrl")
        .and_then(Value::as_str)
        .filter(|s| s.starts_with("http"))
    {
        items.push(MediaItem {
            index: (items.len() + 1) as u32,
            kind: MediaKind::Audio,
            thumbnail: item.pointer("/music/coverLarge").and_then(Value::as_str).map(str::to_string),
            live_photo_video_url: None,
            streams: vec![MediaStream {
                id: "tiktok-music".to_string(),
                url: music_url.to_string(),
                audio_url: None,
                ext: "mp3".to_string(),
                width: None,
                height: None,
                fps: None,
                filesize: None,
                duration: item.pointer("/music/duration").and_then(Value::as_f64),
                bitrate: None,
                label: Some("原声音乐".to_string()),
                vcodec: None,
                acodec: Some("mp3".to_string()),
                is_hls: false,
                http_headers: headers.clone(),
            }],
        });
    }

    if items.is_empty() {
        return Err(CoreError::Parse("TikTok 数据中未发现可下载媒体".to_string()));
    }

    let thumbnail = items.first().and_then(|i| i.thumbnail.clone());
    Ok(MediaCollection {
        id,
        platform: "tiktok".to_string(),
        title,
        author,
        webpage_url: webpage_url.to_string(),
        thumbnail,
        current_index: Some(1),
        items,
        description: desc,
        published_at,
        author_url,
        subtitles: Vec::new(),
    })
}

fn extract_script_by_id<'a>(html: &'a str, id: &str) -> Option<&'a str> {
    let needle = format!("id=\"{id}\"");
    let pos = html.find(&needle)?;
    let after = &html[pos..];
    let open_end = after.find('>')?;
    let body = &after[open_end + 1..];
    let close = body.find("</script>")?;
    Some(body[..close].trim())
}

fn find_item_struct(json: &Value) -> Option<&Value> {
    if let Some(node) = json.pointer("/__DEFAULT_SCOPE__/webapp.video-detail/itemInfo/itemStruct") {
        return Some(node);
    }
    if let Some(map) = json.get("ItemModule").and_then(Value::as_object) {
        return map.values().next();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tiktok_rehydration_video_and_music() {
        let html = r#"<html><body><script id="__UNIVERSAL_DATA_FOR_REHYDRATION__" type="application/json">
        {
          "__DEFAULT_SCOPE__": {
            "webapp.video-detail": {
              "itemInfo": {
                "itemStruct": {
                  "id": "7345678901234567890",
                  "desc": "Cool TikTok clip #rust",
                  "createTime": "1715000000",
                  "author": { "uniqueId": "creator1" },
                  "video": {
                    "duration": 15,
                    "width": 1080,
                    "height": 1920,
                    "originCover": "https://p16.tiktokcdn.com/cover.jpg",
                    "bitrateInfo": [
                      {
                        "GearName": "adapt_lowest_1080_1",
                        "Bitrate": 2400000,
                        "PlayAddr": { "UrlList": ["https://v16.tiktokcdn.com/hd.mp4"], "DataSize": 4500000 }
                      }
                    ]
                  },
                  "music": {
                    "playUrl": "https://sf16.tiktokcdn.com/audio.mp3",
                    "duration": 15
                  }
                }
              }
            }
          }
        }
        </script></body></html>"#;

        let col = parse_tiktok_html(html, "https://www.tiktok.com/@creator1/video/7345678901234567890").unwrap();
        assert_eq!(col.platform, "tiktok");
        assert_eq!(col.author.as_deref(), Some("creator1"));
        assert_eq!(col.items.len(), 2);
        assert_eq!(col.items[0].kind, MediaKind::Video);
        assert_eq!(col.items[0].streams[0].url, "https://v16.tiktokcdn.com/hd.mp4");
        assert_eq!(col.items[1].kind, MediaKind::Audio);
    }
}
