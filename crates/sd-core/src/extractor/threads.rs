use crate::error::CoreError;
use crate::extractor::{ExtractContext, ExtractFuture, SiteExtractor};
use crate::model::{MediaCollection, MediaItem, MediaKind, MediaStream};
use crate::transfer::build_http_client;
use serde_json::Value;
use std::collections::HashMap;
use url::Url;

const THREADS_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub struct ThreadsExtractor;

pub fn is_threads_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    host == "threads.net"
        || host.ends_with(".threads.net")
        || host == "threads.com"
        || host.ends_with(".threads.com")
}

pub fn extract_threads_code(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw).ok()?;
    let segs: Vec<&str> = parsed.path().split('/').filter(|s| !s.is_empty()).collect();
    for pair in segs.windows(2) {
        if pair[0] == "post" || pair[0] == "t" {
            let code = pair[1].trim();
            if !code.is_empty() {
                return Some(code.to_string());
            }
        }
    }
    None
}

impl SiteExtractor for ThreadsExtractor {
    fn name(&self) -> &'static str {
        "threads"
    }

    fn can_handle(&self, url: &str) -> bool {
        is_threads_url(url) && extract_threads_code(url).is_some()
    }

    fn extract<'a>(&'a self, url: &'a str, ctx: &'a ExtractContext) -> ExtractFuture<'a> {
        Box::pin(async move {
            let code = extract_threads_code(url)
                .ok_or_else(|| CoreError::InvalidUrl("无法提取 Threads 帖子编号".to_string()))?;
            let client = build_http_client(&ctx.proxy, THREADS_UA)?;
            let cookies = ctx.resolve_cookies(url).await;

            let mut req = client
                .get(url)
                .header("Accept", "text/html,application/xhtml+xml")
                .header("Sec-Fetch-Mode", "navigate");
            if let Some(cookie) = cookies.as_deref() {
                req = req.header("Cookie", cookie);
            }
            let html = req
                .send()
                .await
                .map_err(|e| CoreError::Network(format!("Threads page request failed: {e}")))?
                .text()
                .await
                .map_err(|e| CoreError::Network(format!("Failed reading Threads HTML: {e}")))?;

            parse_threads_html(&html, &code, url)
        })
    }
}

pub fn parse_threads_html(
    html: &str,
    code: &str,
    webpage_url: &str,
) -> Result<MediaCollection, CoreError> {
    for candidate in extract_json_scripts(html) {
        if let Ok(json) = serde_json::from_str::<Value>(candidate) {
            if let Some(post) = find_threads_post_node(&json, code) {
                if let Ok(collection) = parse_threads_post_node(post, code, webpage_url) {
                    return Ok(collection);
                }
            }
        }
    }

    if let Some(og_image) = extract_meta_content(html, "og:image") {
        let title = extract_meta_content(html, "og:title")
            .unwrap_or_else(|| format!("Threads {code}"));
        let description = extract_meta_content(html, "og:description");
        return Ok(MediaCollection {
            id: code.to_string(),
            platform: "threads".to_string(),
            title,
            author: None,
            webpage_url: webpage_url.to_string(),
            thumbnail: Some(og_image.clone()),
            current_index: None,
            items: vec![MediaItem {
                index: 1,
                kind: MediaKind::Image,
                thumbnail: Some(og_image.clone()),
                live_photo_video_url: None,
                streams: vec![MediaStream {
                    id: "threads-og-image".to_string(),
                    url: og_image,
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
            description,
            ..Default::default()
        });
    }

    Err(CoreError::Parse(
        "未在 Threads 页面中解析到可下载的视频或图片".to_string(),
    ))
}

pub fn parse_threads_post_node(
    post: &Value,
    code: &str,
    webpage_url: &str,
) -> Result<MediaCollection, CoreError> {
    let author = post
        .pointer("/user/username")
        .and_then(Value::as_str)
        .map(str::to_string);
    let author_url = author
        .as_deref()
        .map(|u| format!("https://www.threads.net/@{u}"));
    let caption = post
        .pointer("/caption/text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let title = caption
        .clone()
        .map(|c| c.chars().take(60).collect())
        .unwrap_or_else(|| format!("Threads {code}"));
    let published_at = post
        .get("taken_at")
        .and_then(Value::as_u64)
        .map(|ts| ts.to_string());

    let mut items = Vec::new();
    if let Some(carousel) = post.get("carousel_media").and_then(Value::as_array) {
        for child in carousel {
            if let Some(item) = extract_threads_media_item(child, (items.len() + 1) as u32) {
                items.push(item);
            }
        }
    }
    if items.is_empty() {
        if let Some(item) = extract_threads_media_item(post, 1) {
            items.push(item);
        }
    }
    if items.is_empty() {
        return Err(CoreError::Parse(
            "Threads 帖子中未找到媒体资源".to_string(),
        ));
    }

    let thumbnail = items.first().and_then(|i| i.thumbnail.clone());
    Ok(MediaCollection {
        id: code.to_string(),
        platform: "threads".to_string(),
        title,
        author,
        webpage_url: webpage_url.to_string(),
        thumbnail,
        current_index: None,
        items,
        description: caption,
        published_at,
        author_url,
        subtitles: Vec::new(),
    })
}

fn extract_threads_media_item(node: &Value, index: u32) -> Option<MediaItem> {
    let thumb = best_image_candidate(node).map(|(url, _, _)| url);
    if let Some(videos) = node.get("video_versions").and_then(Value::as_array) {
        let mut streams = Vec::new();
        for (i, v) in videos.iter().enumerate() {
            let Some(url) = v.get("url").and_then(Value::as_str) else {
                continue;
            };
            let width = v.get("width").and_then(Value::as_u64).map(|x| x as u32);
            let height = v.get("height").and_then(Value::as_u64).map(|x| x as u32);
            streams.push(MediaStream {
                id: format!("threads-video-{i}"),
                url: url.to_string(),
                audio_url: None,
                ext: "mp4".to_string(),
                width,
                height,
                fps: None,
                filesize: None,
                duration: None,
                bitrate: None,
                label: height.map(|h| format!("{h}p")).or_else(|| Some("MP4".to_string())),
                vcodec: Some("h264".to_string()),
                acodec: Some("aac".to_string()),
                is_hls: false,
                http_headers: HashMap::new(),
            });
        }
        streams.sort_by(|a, b| b.height.unwrap_or(0).cmp(&a.height.unwrap_or(0)));
        if !streams.is_empty() {
            return Some(MediaItem {
                index,
                kind: MediaKind::Video,
                thumbnail: thumb,
                live_photo_video_url: None,
                streams,
            });
        }
    }

    let (img_url, width, height) = best_image_candidate(node)?;
    Some(MediaItem {
        index,
        kind: MediaKind::Image,
        thumbnail: Some(img_url.clone()),
        live_photo_video_url: None,
        streams: vec![MediaStream {
            id: format!("threads-image-{index}"),
            url: img_url,
            audio_url: None,
            ext: "jpg".to_string(),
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
    })
}

fn best_image_candidate(node: &Value) -> Option<(String, Option<u32>, Option<u32>)> {
    let candidates = node
        .pointer("/image_versions2/candidates")
        .and_then(Value::as_array)?;
    candidates
        .iter()
        .filter_map(|c| {
            let url = c.get("url").and_then(Value::as_str)?.to_string();
            let w = c.get("width").and_then(Value::as_u64).map(|x| x as u32);
            let h = c.get("height").and_then(Value::as_u64).map(|x| x as u32);
            Some((url, w, h))
        })
        .max_by_key(|(_, w, h)| (w.unwrap_or(0) as u64) * (h.unwrap_or(0) as u64))
}

fn find_threads_post_node<'a>(value: &'a Value, code: &str) -> Option<&'a Value> {
    match value {
        Value::Object(map) => {
            if map.get("code").and_then(Value::as_str) == Some(code)
                && (map.contains_key("video_versions")
                    || map.contains_key("image_versions2")
                    || map.contains_key("carousel_media"))
            {
                return Some(value);
            }
            for child in map.values() {
                if let Some(found) = find_threads_post_node(child, code) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => {
            for child in arr {
                if let Some(found) = find_threads_post_node(child, code) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn extract_json_scripts(html: &str) -> Vec<&str> {
    let mut results = Vec::new();
    let mut rest = html;
    while let Some(start_tag) = rest.find("<script") {
        let after_start = &rest[start_tag..];
        let Some(tag_end) = after_start.find('>') else {
            break;
        };
        let header = &after_start[..tag_end];
        let content_start = &after_start[tag_end + 1..];
        let Some(close_idx) = content_start.find("</script>") else {
            break;
        };
        if header.contains("application/json") {
            let body = content_start[..close_idx].trim();
            if body.starts_with('{') || body.starts_with('[') {
                results.push(body);
            }
        }
        rest = &content_start[close_idx + 9..];
    }
    results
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
    fn recognizes_threads_urls_and_codes() {
        assert!(is_threads_url("https://www.threads.net/@zuck/post/C9AbCdEf123"));
        assert!(is_threads_url("https://www.threads.com/@demo/post/XYZ987"));
        assert_eq!(
            extract_threads_code("https://www.threads.net/@zuck/post/C9AbCdEf123").as_deref(),
            Some("C9AbCdEf123")
        );
    }

    #[test]
    fn parses_threads_carousel_and_video_from_embedded_json() {
        let html = r#"
        <html><head></head><body>
        <script type="application/json" data-sjs>
        {
          "require": [{
            "post": {
              "code": "C9AbCdEf123",
              "taken_at": 1710000000,
              "user": { "username": "demo_user" },
              "caption": { "text": "Threads carousel post" },
              "carousel_media": [
                {
                  "image_versions2": {
                    "candidates": [
                      { "url": "https://cdn.threads.net/p1_small.jpg", "width": 640, "height": 640 },
                      { "url": "https://cdn.threads.net/p1_orig.jpg", "width": 1440, "height": 1440 }
                    ]
                  }
                },
                {
                  "image_versions2": {
                    "candidates": [{ "url": "https://cdn.threads.net/v2_thumb.jpg", "width": 720, "height": 1280 }]
                  },
                  "video_versions": [
                    { "url": "https://cdn.threads.net/v2_720.mp4", "width": 720, "height": 1280 }
                  ]
                }
              ]
            }
          }]
        }
        </script></body></html>
        "#;

        let col = parse_threads_html(
            html,
            "C9AbCdEf123",
            "https://www.threads.net/@demo_user/post/C9AbCdEf123",
        )
        .unwrap();

        assert_eq!(col.platform, "threads");
        assert_eq!(col.author.as_deref(), Some("demo_user"));
        assert_eq!(col.items.len(), 2);
        assert_eq!(col.items[0].kind, MediaKind::Image);
        assert_eq!(col.items[0].streams[0].url, "https://cdn.threads.net/p1_orig.jpg");
        assert_eq!(col.items[1].kind, MediaKind::Video);
        assert_eq!(col.items[1].streams[0].url, "https://cdn.threads.net/v2_720.mp4");
    }
}
