use crate::error::CoreError;
use crate::extractor::{ExtractContext, ExtractFuture, SiteExtractor};
use crate::model::{MediaCollection, MediaItem, MediaKind, MediaStream};
use std::collections::HashMap;
use url::Url;

const VIDEO_EXTS: &[&str] = &["mp4", "mov", "m4v", "webm", "m3u8"];
const IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "avif", "heic"];

pub struct DirectMediaExtractor;

fn detect_direct_media(url: &str) -> Option<(MediaKind, String, bool)> {
    let parsed = Url::parse(url).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let last_segment = parsed.path().rsplit('/').next()?;
    let (_, raw_ext) = last_segment.rsplit_once('.')?;
    let ext = raw_ext.to_ascii_lowercase();
    if VIDEO_EXTS.contains(&ext.as_str()) {
        let is_hls = ext == "m3u8";
        let out_ext = if is_hls { "mp4".to_string() } else { ext };
        return Some((MediaKind::Video, out_ext, is_hls));
    }
    if IMAGE_EXTS.contains(&ext.as_str()) {
        let out_ext = if ext == "jpeg" { "jpg".to_string() } else { ext };
        return Some((MediaKind::Image, out_ext, false));
    }
    None
}

impl SiteExtractor for DirectMediaExtractor {
    fn name(&self) -> &'static str {
        "direct"
    }

    fn can_handle(&self, url: &str) -> bool {
        detect_direct_media(url).is_some()
    }

    fn extract<'a>(&'a self, url: &'a str, _ctx: &'a ExtractContext) -> ExtractFuture<'a> {
        Box::pin(async move {
            let (kind, ext, is_hls) = detect_direct_media(url)
                .ok_or_else(|| CoreError::Unsupported("Not a direct media URL".to_string()))?;
            let parsed = Url::parse(url)
                .map_err(|e| CoreError::InvalidUrl(format!("Invalid URL: {e}")))?;
            let filename = parsed
                .path()
                .rsplit('/')
                .next()
                .filter(|s| !s.is_empty())
                .unwrap_or("media")
                .to_string();
            let title = filename
                .rsplit_once('.')
                .map(|(stem, _)| stem.to_string())
                .unwrap_or(filename);
            let thumbnail = if kind == MediaKind::Image {
                Some(url.to_string())
            } else {
                None
            };
            Ok(MediaCollection {
                id: uuid::Uuid::new_v4().to_string(),
                platform: "direct".to_string(),
                title,
                author: parsed.host_str().map(str::to_string),
                webpage_url: url.to_string(),
                thumbnail: thumbnail.clone(),
                current_index: None,
                items: vec![MediaItem {
                    index: 1,
                    kind: kind.clone(),
                    thumbnail,
                    live_photo_video_url: None,
                    streams: vec![MediaStream {
                        id: if is_hls { "hls".into() } else { "direct".into() },
                        url: url.to_string(),
                        audio_url: None,
                        ext,
                        width: None,
                        height: None,
                        fps: None,
                        filesize: None,
                        duration: None,
                        bitrate: None,
                        label: Some(if is_hls {
                            "HLS".into()
                        } else if kind == MediaKind::Image {
                            "image".into()
                        } else {
                            "video".into()
                        }),
                        vcodec: None,
                        acodec: None,
                        is_hls,
                        http_headers: HashMap::new(),
                    }],
                }],
                ..Default::default()
            })
        })
    }
}
