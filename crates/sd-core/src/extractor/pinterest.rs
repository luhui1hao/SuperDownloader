use crate::error::CoreError;
use crate::extractor::{ExtractContext, ExtractFuture, SiteExtractor};
use crate::model::{MediaCollection, MediaItem, MediaKind, MediaStream};
use crate::transfer::build_http_client;
use serde_json::Value;
use std::collections::HashMap;
use url::Url;

const PINTEREST_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub struct PinterestExtractor;

pub fn is_pinterest_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    host == "pin.it"
        || host == "pinterest.com"
        || host.ends_with(".pinterest.com")
        || host.contains(".pinterest.")
        || host.starts_with("pinterest.")
}

impl SiteExtractor for PinterestExtractor {
    fn name(&self) -> &'static str {
        "pinterest"
    }

    fn can_handle(&self, url: &str) -> bool {
        is_pinterest_url(url)
    }

    fn extract<'a>(&'a self, url: &'a str, ctx: &'a ExtractContext) -> ExtractFuture<'a> {
        Box::pin(async move {
            let client = build_http_client(&ctx.proxy, PINTEREST_UA)?;
            let cookies = ctx.resolve_cookies(url).await;
            let mut req = client.get(url).header("Accept", "text/html,application/xhtml+xml");
            if let Some(cookie) = cookies.as_deref() {
                req = req.header("Cookie", cookie);
            }
            let resp = req
                .send()
                .await
                .map_err(|e| CoreError::Network(format!("Pinterest request failed: {e}")))?;
            let final_url = resp.url().to_string();
            let html = resp
                .text()
                .await
                .map_err(|e| CoreError::Network(format!("Failed reading Pinterest HTML: {e}")))?;

            parse_pinterest_html(&html, &final_url)
        })
    }
}

pub fn parse_pinterest_html(html: &str, webpage_url: &str) -> Result<MediaCollection, CoreError> {
    let pin_id = extract_pin_id(webpage_url).unwrap_or_else(|| "pinterest".to_string());

    // 1. Parse __PWS_DATA__ or embedded JSON containing pin video / orig image
    for json_str in extract_json_blocks(html) {
        if let Ok(json) = serde_json::from_str::<Value>(json_str) {
            if let Some(pin_node) = find_pin_node(&json) {
                if let Ok(col) = parse_pinterest_pin_node(pin_node, &pin_id, webpage_url) {
                    return Ok(col);
                }
            }
        }
    }

    // 2. Fallback to og:image / pinimg originals
    if let Some(og_image) = extract_meta_content(html, "og:image") {
        let orig_url = upgrade_pinimg_to_orig(&og_image);
        let title = extract_meta_content(html, "og:title")
            .unwrap_or_else(|| format!("Pinterest {pin_id}"));
        let desc = extract_meta_content(html, "og:description");
        return Ok(MediaCollection {
            id: pin_id,
            platform: "pinterest".to_string(),
            title,
            author: None,
            webpage_url: webpage_url.to_string(),
            thumbnail: Some(orig_url.clone()),
            current_index: None,
            items: vec![MediaItem {
                index: 1,
                kind: MediaKind::Image,
                thumbnail: Some(orig_url.clone()),
                live_photo_video_url: None,
                streams: vec![MediaStream {
                    id: "pin-orig".to_string(),
                    url: orig_url,
                    audio_url: None,
                    ext: "jpg".to_string(),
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
                    http_headers: HashMap::new(),
                }],
            }],
            description: desc,
            ..Default::default()
        });
    }

    Err(CoreError::Parse(
        "未在 Pinterest 页面中解析到可下载的图片或视频".to_string(),
    ))
}

fn parse_pinterest_pin_node(
    pin: &Value,
    fallback_id: &str,
    webpage_url: &str,
) -> Result<MediaCollection, CoreError> {
    let id = pin
        .get("id")
        .or_else(|| pin.get("entityId"))
        .and_then(Value::as_str)
        .unwrap_or(fallback_id)
        .to_string();
    let description = pin
        .get("description")
        .or_else(|| pin.get("closeup_unified_description"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let title = pin
        .get("title")
        .or_else(|| pin.get("grid_title"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| description.clone().map(|d| d.chars().take(60).collect()))
        .unwrap_or_else(|| format!("Pinterest {id}"));
    let author = pin
        .pointer("/pinner/username")
        .or_else(|| pin.pointer("/pinner/full_name"))
        .and_then(Value::as_str)
        .map(str::to_string);

    let orig_image = pin
        .pointer("/images/orig/url")
        .and_then(Value::as_str)
        .map(upgrade_pinimg_to_orig);

    if let Some(video_list) = pin.pointer("/videos/video_list").and_then(Value::as_object) {
        let mut streams = Vec::new();
        for (key, val) in video_list {
            let Some(url) = val.get("url").and_then(Value::as_str) else {
                continue;
            };
            let is_hls = url.contains(".m3u8") || key.contains("HLS");
            let width = val.get("width").and_then(Value::as_u64).map(|v| v as u32);
            let height = val.get("height").and_then(Value::as_u64).map(|v| v as u32);
            let duration = val.get("duration").and_then(Value::as_f64).map(|ms| ms / 1000.0);
            streams.push(MediaStream {
                id: format!("pin-{key}"),
                url: url.to_string(),
                audio_url: None,
                ext: "mp4".to_string(),
                width,
                height,
                fps: None,
                filesize: None,
                duration,
                bitrate: None,
                label: Some(if is_hls { format!("{key} (HLS)") } else { key.clone() }),
                vcodec: Some("h264".to_string()),
                acodec: Some("aac".to_string()),
                is_hls,
                http_headers: HashMap::new(),
            });
        }
        streams.sort_by(|a, b| {
            (!a.is_hls)
                .cmp(&(!b.is_hls))
                .reverse()
                .then_with(|| b.height.unwrap_or(0).cmp(&a.height.unwrap_or(0)))
        });
        if !streams.is_empty() {
            return Ok(MediaCollection {
                id,
                platform: "pinterest".to_string(),
                title,
                author,
                webpage_url: webpage_url.to_string(),
                thumbnail: orig_image.clone(),
                current_index: None,
                items: vec![MediaItem {
                    index: 1,
                    kind: MediaKind::Video,
                    thumbnail: orig_image,
                    live_photo_video_url: None,
                    streams,
                }],
                description,
                ..Default::default()
            });
        }
    }

    if let Some(img_url) = orig_image {
        let width = pin
            .pointer("/images/orig/width")
            .and_then(Value::as_u64)
            .map(|v| v as u32);
        let height = pin
            .pointer("/images/orig/height")
            .and_then(Value::as_u64)
            .map(|v| v as u32);
        let ext = if img_url.to_ascii_lowercase().ends_with(".png") {
            "png"
        } else if img_url.to_ascii_lowercase().ends_with(".gif") {
            "gif"
        } else {
            "jpg"
        };
        return Ok(MediaCollection {
            id,
            platform: "pinterest".to_string(),
            title,
            author,
            webpage_url: webpage_url.to_string(),
            thumbnail: Some(img_url.clone()),
            current_index: None,
            items: vec![MediaItem {
                index: 1,
                kind: MediaKind::Image,
                thumbnail: Some(img_url.clone()),
                live_photo_video_url: None,
                streams: vec![MediaStream {
                    id: "pin-orig".to_string(),
                    url: img_url,
                    audio_url: None,
                    ext: ext.to_string(),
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
                    http_headers: HashMap::new(),
                }],
            }],
            description,
            ..Default::default()
        });
    }

    Err(CoreError::Parse("Pinterest 节点不包含媒体链接".to_string()))
}

fn extract_pin_id(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw).ok()?;
    let segs: Vec<&str> = parsed.path().split('/').filter(|s| !s.is_empty()).collect();
    for pair in segs.windows(2) {
        if pair[0] == "pin" {
            return Some(pair[1].to_string());
        }
    }
    None
}

fn upgrade_pinimg_to_orig(url: &str) -> String {
    for size in ["/236x/", "/474x/", "/564x/", "/736x/", "/1200x/"] {
        if url.contains(size) {
            return url.replace(size, "/originals/");
        }
    }
    url.to_string()
}

fn find_pin_node(value: &Value) -> Option<&Value> {
    match value {
        Value::Object(map) => {
            if map.get("images").and_then(|v| v.pointer("/orig/url")).is_some()
                || map.get("videos").and_then(|v| v.get("video_list")).is_some()
            {
                return Some(value);
            }
            for child in map.values() {
                if let Some(found) = find_pin_node(child) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => {
            for child in arr {
                if let Some(found) = find_pin_node(child) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn extract_json_blocks(html: &str) -> Vec<&str> {
    let mut blocks = Vec::new();
    let mut rest = html;
    while let Some(pos) = rest.find("<script") {
        let after = &rest[pos..];
        let Some(tag_end) = after.find('>') else {
            break;
        };
        let tag = &after[..tag_end];
        let content = &after[tag_end + 1..];
        let Some(close) = content.find("</script>") else {
            break;
        };
        if tag.contains("application/json") || tag.contains("__PWS_DATA__") {
            let trimmed = content[..close].trim();
            if trimmed.starts_with('{') {
                blocks.push(trimmed);
            }
        }
        rest = &content[close + 9..];
    }
    blocks
}

fn extract_meta_content(html: &str, property: &str) -> Option<String> {
    let marker = format!("property=\"{property}\"");
    let pos = html.find(&marker)?;
    let slice = &html[pos..html.len().min(pos + 600)];
    let content_pos = slice.find("content=\"")?;
    let val_start = &slice[content_pos + 9..];
    let val_end = val_start.find('"')?;
    Some(val_start[..val_end].replace("&amp;", "&"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pinterest_video_and_upgrades_orig_image() {
        assert!(is_pinterest_url("https://www.pinterest.com/pin/123456789/"));
        assert!(is_pinterest_url("https://pin.it/abc123"));

        let html = r#"<script id="__PWS_DATA__" type="application/json">
        {
          "props": {
            "pin": {
              "id": "123456789",
              "title": "Design Poster",
              "pinner": { "username": "designer" },
              "images": { "orig": { "url": "https://i.pinimg.com/736x/aa/bb/cc.jpg", "width": 1200, "height": 1800 } },
              "videos": {
                "video_list": {
                  "V_720P": { "url": "https://v1.pinimg.com/videos/720p.mp4", "width": 720, "height": 1280, "duration": 10000 },
                  "V_HLSV4": { "url": "https://v1.pinimg.com/videos/master.m3u8", "width": 720, "height": 1280 }
                }
              }
            }
          }
        }
        </script>"#;

        let col = parse_pinterest_html(html, "https://www.pinterest.com/pin/123456789/").unwrap();
        assert_eq!(col.platform, "pinterest");
        assert_eq!(col.thumbnail.as_deref(), Some("https://i.pinimg.com/originals/aa/bb/cc.jpg"));
        assert_eq!(col.items[0].kind, MediaKind::Video);
        assert_eq!(col.items[0].streams[0].url, "https://v1.pinimg.com/videos/720p.mp4");
        assert!(!col.items[0].streams[0].is_hls);
    }
}
