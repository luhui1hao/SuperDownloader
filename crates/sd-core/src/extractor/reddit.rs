use crate::error::CoreError;
use crate::extractor::{ExtractContext, ExtractFuture, SiteExtractor};
use crate::model::{MediaCollection, MediaItem, MediaKind, MediaStream};
use crate::transfer::build_http_client;
use serde_json::Value;
use std::collections::HashMap;
use url::Url;

const REDDIT_UA: &str = "SuperDownloader/0.2 (Mobile Media Extractor)";

pub struct RedditExtractor;

pub fn is_reddit_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    host == "reddit.com"
        || host.ends_with(".reddit.com")
        || host == "redd.it"
        || host == "v.redd.it"
}

impl SiteExtractor for RedditExtractor {
    fn name(&self) -> &'static str {
        "reddit"
    }

    fn can_handle(&self, url: &str) -> bool {
        is_reddit_url(url)
    }

    fn extract<'a>(&'a self, url: &'a str, ctx: &'a ExtractContext) -> ExtractFuture<'a> {
        Box::pin(async move {
            let client = build_http_client(&ctx.proxy, REDDIT_UA)?;
            let cookies = match ctx.resolve_cookies(url).await {
                Some(c) if !c.trim().is_empty() => Some(c),
                _ => ctx.resolve_cookies("https://www.reddit.com/").await,
            };

            // Resolve /s/ share links or redd.it short links first.
            let mut canonical_url = url.to_string();
            if canonical_url.contains("/s/") || canonical_url.contains("redd.it/") {
                let mut req = client.get(url);
                if let Some(cookie_header) = cookies.as_deref() {
                    req = req.header("Cookie", cookie_header);
                }
                let resp = req
                    .send()
                    .await
                    .map_err(|e| CoreError::Network(format!("Reddit redirect failed: {e}")))?;
                if resp.status() == reqwest::StatusCode::FORBIDDEN {
                    return Err(CoreError::AuthRequired(
                        "Reddit blocked access to the share link; retry with a Reddit login"
                            .to_string(),
                    ));
                }
                canonical_url = resp.url().to_string();
            }

            let json_url = to_reddit_json_url(&canonical_url)?;
            let mut req = client.get(&json_url);
            if let Some(cookie_header) = cookies.as_deref() {
                req = req.header("Cookie", cookie_header);
            }
            let resp = req
                .send()
                .await
                .map_err(|e| CoreError::Network(format!("Reddit JSON request failed: {e}")))?;

            if resp.status() == reqwest::StatusCode::FORBIDDEN
                || resp.status() == reqwest::StatusCode::UNAUTHORIZED
            {
                return Err(CoreError::AuthRequired(
                    "Reddit requires login to access this post".to_string(),
                ));
            }
            if !resp.status().is_success() {
                return Err(CoreError::Network(format!(
                    "Reddit returned HTTP {}",
                    resp.status()
                )));
            }

            let json: Value = resp
                .json()
                .await
                .map_err(|e| CoreError::Parse(format!("Invalid Reddit JSON: {e}")))?;
            parse_reddit_post_json(&json, &canonical_url)
        })
    }
}

fn to_reddit_json_url(raw: &str) -> Result<String, CoreError> {
    let mut parsed =
        Url::parse(raw).map_err(|e| CoreError::InvalidUrl(format!("Invalid Reddit URL: {e}")))?;
    let trimmed_path = parsed.path().trim_end_matches('/');
    if !trimmed_path.ends_with(".json") {
        parsed.set_path(&format!("{trimmed_path}.json"));
    }
    parsed.set_query(Some("raw_json=1"));
    Ok(parsed.to_string())
}

pub fn parse_reddit_post_json(
    json: &Value,
    webpage_url: &str,
) -> Result<MediaCollection, CoreError> {
    let post = json
        .pointer("/0/data/children/0/data")
        .ok_or_else(|| CoreError::Parse("Missing Reddit post payload".to_string()))?;

    let id = post
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("reddit")
        .to_string();
    let title = post
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("Reddit Post")
        .to_string();
    let author = post
        .get("author")
        .and_then(Value::as_str)
        .map(str::to_string);

    // Handle crossposts transparently.
    let media_post = post
        .pointer("/crosspost_parent_list/0")
        .unwrap_or(post);

    // 1. Reddit Video (HLS + fallback MP4)
    if let Some(video) = media_post
        .pointer("/secure_media/reddit_video")
        .or_else(|| media_post.pointer("/media/reddit_video"))
    {
        let mut streams = Vec::new();
        let width = video.get("width").and_then(Value::as_u64).map(|v| v as u32);
        let height = video
            .get("height")
            .and_then(Value::as_u64)
            .map(|v| v as u32);
        let duration = video.get("duration").and_then(Value::as_f64);

        if let Some(hls_url) = video.get("hls_url").and_then(Value::as_str) {
            streams.push(MediaStream {
                id: "reddit-hls".to_string(),
                url: hls_url.to_string(),
                audio_url: None,
                ext: "mp4".to_string(),
                width,
                height,
                fps: None,
                filesize: None,
                duration,
                bitrate: None,
                label: Some("HLS (with audio)".to_string()),
                vcodec: Some("h264".to_string()),
                acodec: Some("aac".to_string()),
                is_hls: true,
                http_headers: HashMap::new(),
            });
        }
        if let Some(fallback_url) = video.get("fallback_url").and_then(Value::as_str) {
            let has_audio = video
                .get("has_audio")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let audio_url = if has_audio {
                derive_reddit_audio_url(fallback_url)
            } else {
                None
            };
            streams.push(MediaStream {
                id: "reddit-mp4".to_string(),
                url: fallback_url.to_string(),
                audio_url,
                ext: "mp4".to_string(),
                width,
                height,
                fps: None,
                filesize: None,
                duration,
                bitrate: None,
                label: height.map(|h| format!("{h}p")).or_else(|| Some("MP4".into())),
                vcodec: Some("h264".to_string()),
                acodec: if has_audio {
                    Some("aac".to_string())
                } else {
                    None
                },
                is_hls: false,
                http_headers: HashMap::new(),
            });
        }

        if !streams.is_empty() {
            let thumbnail = media_post
                .get("thumbnail")
                .and_then(Value::as_str)
                .filter(|t| t.starts_with("http"))
                .map(str::to_string);
            return Ok(MediaCollection {
                id,
                platform: "reddit".to_string(),
                title,
                author,
                webpage_url: webpage_url.to_string(),
                thumbnail: thumbnail.clone(),
                current_index: None,
                items: vec![MediaItem {
                    index: 1,
                    kind: MediaKind::Video,
                    thumbnail,
                    live_photo_video_url: None,
                    streams,
                }],
                description: post
                    .get("selftext")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string),
                ..Default::default()
            });
        }
    }

    // 2. Multi-image gallery
    if let (Some(gallery_items), Some(metadata)) = (
        media_post
            .pointer("/gallery_data/items")
            .and_then(Value::as_array),
        media_post.get("media_metadata").and_then(Value::as_object),
    ) {
        let mut items = Vec::new();
        for entry in gallery_items {
            let Some(media_id) = entry.get("media_id").and_then(Value::as_str) else {
                continue;
            };
            let Some(meta) = metadata.get(media_id) else {
                continue;
            };
            let Some(img_url) = meta
                .pointer("/s/u")
                .or_else(|| meta.pointer("/s/gif"))
                .and_then(Value::as_str)
            else {
                continue;
            };
            let width = meta.pointer("/s/x").and_then(Value::as_u64).map(|v| v as u32);
            let height = meta.pointer("/s/y").and_then(Value::as_u64).map(|v| v as u32);
            let ext = mime_to_ext(meta.get("m").and_then(Value::as_str));
            items.push(MediaItem {
                index: (items.len() + 1) as u32,
                kind: MediaKind::Image,
                thumbnail: Some(img_url.to_string()),
                live_photo_video_url: None,
                streams: vec![MediaStream {
                    id: "image".to_string(),
                    url: img_url.to_string(),
                    audio_url: None,
                    ext,
                    width,
                    height,
                    fps: None,
                    filesize: None,
                    duration: None,
                    bitrate: None,
                    label: Some("orig".to_string()),
                    vcodec: None,
                    acodec: None,
                    is_hls: false,
                    http_headers: HashMap::new(),
                }],
            });
        }
        if !items.is_empty() {
            let thumbnail = items.first().and_then(|i| i.thumbnail.clone());
            return Ok(MediaCollection {
                id,
                platform: "reddit".to_string(),
                title,
                author,
                webpage_url: webpage_url.to_string(),
                thumbnail,
                current_index: None,
                items,
                description: post
                    .get("selftext")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string),
                ..Default::default()
            });
        }
    }

    // 3. Single image post (i.redd.it / url_overridden_by_dest)
    if let Some(dest_url) = media_post
        .get("url_overridden_by_dest")
        .or_else(|| media_post.get("url"))
        .and_then(Value::as_str)
    {
        if is_direct_image_url(dest_url) {
            return Ok(MediaCollection {
                id,
                platform: "reddit".to_string(),
                title,
                author,
                webpage_url: webpage_url.to_string(),
                thumbnail: Some(dest_url.to_string()),
                current_index: None,
                items: vec![MediaItem {
                    index: 1,
                    kind: MediaKind::Image,
                    thumbnail: Some(dest_url.to_string()),
                    live_photo_video_url: None,
                    streams: vec![MediaStream {
                        id: "image".to_string(),
                        url: dest_url.to_string(),
                        audio_url: None,
                        ext: ext_from_url(dest_url),
                        width: None,
                        height: None,
                        fps: None,
                        filesize: None,
                        duration: None,
                        bitrate: None,
                        label: Some("orig".to_string()),
                        vcodec: None,
                        acodec: None,
                        is_hls: false,
                        http_headers: HashMap::new(),
                    }],
                }],
                description: post
                    .get("selftext")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string),
                ..Default::default()
            });
        }
    }

    Err(CoreError::Parse(
        "No downloadable video or image media found in this Reddit post".to_string(),
    ))
}

fn derive_reddit_audio_url(fallback_url: &str) -> Option<String> {
    let mut parsed = Url::parse(fallback_url).ok()?;
    let path = parsed.path().to_string();
    let (prefix, _) = path.rsplit_once('/')?;
    parsed.set_path(&format!("{prefix}/DASH_AUDIO_128.mp4"));
    parsed.set_query(None);
    Some(parsed.to_string())
}

fn mime_to_ext(mime: Option<&str>) -> String {
    match mime.unwrap_or("") {
        "image/png" => "png".to_string(),
        "image/webp" => "webp".to_string(),
        "image/gif" => "gif".to_string(),
        _ => "jpg".to_string(),
    }
}

fn is_direct_image_url(url: &str) -> bool {
    Url::parse(url).ok().is_some_and(|parsed| {
        let lower = parsed.path().to_ascii_lowercase();
        [".jpg", ".jpeg", ".png", ".webp", ".gif"]
            .iter()
            .any(|suffix| lower.ends_with(suffix))
    })
}

fn ext_from_url(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|u| {
            u.path()
                .rsplit_once('.')
                .map(|(_, ext)| ext.to_ascii_lowercase())
        })
        .map(|ext| if ext == "jpeg" { "jpg".into() } else { ext })
        .unwrap_or_else(|| "jpg".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_reddit_video_and_gallery_posts() {
        let video_post = serde_json::json!([{
            "data": {
                "children": [{
                    "data": {
                        "id": "abc123",
                        "title": "Cool clip",
                        "author": "poster",
                        "secure_media": {
                            "reddit_video": {
                                "hls_url": "https://v.redd.it/xyz/HLSPlaylist.m3u8",
                                "fallback_url": "https://v.redd.it/xyz/DASH_720.mp4?source=fallback",
                                "width": 720,
                                "height": 1280,
                                "duration": 12,
                                "has_audio": true
                            }
                        }
                    }
                }]
            }
        }]);
        let col = parse_reddit_post_json(&video_post, "https://www.reddit.com/r/test/comments/abc123/")
            .unwrap();
        assert_eq!(col.items[0].kind, MediaKind::Video);
        assert!(col.items[0].streams[0].is_hls);
        assert_eq!(
            col.items[0].streams[1].audio_url.as_deref(),
            Some("https://v.redd.it/xyz/DASH_AUDIO_128.mp4")
        );

        let gallery_post = serde_json::json!([{
            "data": {
                "children": [{
                    "data": {
                        "id": "gal1",
                        "title": "Gallery",
                        "author": "artist",
                        "gallery_data": { "items": [{ "media_id": "m1" }, { "media_id": "m2" }] },
                        "media_metadata": {
                            "m1": { "m": "image/png", "s": { "u": "https://i.redd.it/1.png", "x": 1000, "y": 800 } },
                            "m2": { "m": "image/jpeg", "s": { "u": "https://i.redd.it/2.jpg", "x": 1200, "y": 900 } }
                        }
                    }
                }]
            }
        }]);
        let gcol = parse_reddit_post_json(&gallery_post, "https://www.reddit.com/r/test/comments/gal1/")
            .unwrap();
        assert_eq!(gcol.items.len(), 2);
        assert_eq!(gcol.items[0].streams[0].ext, "png");
        assert_eq!(gcol.items[1].streams[0].ext, "jpg");
    }
}
