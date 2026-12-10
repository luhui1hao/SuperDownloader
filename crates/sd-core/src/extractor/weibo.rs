use crate::error::CoreError;
use crate::extractor::{ExtractContext, ExtractFuture, SiteExtractor};
use crate::model::{MediaCollection, MediaItem, MediaKind, MediaStream};
use crate::transfer::build_http_client;
use serde_json::Value;
use std::collections::HashMap;
use url::Url;

const WEIBO_MOBILE_UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_6 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.6 Mobile/15E148 Safari/604.1";
const WEIBO_REFERER: &str = "https://m.weibo.cn/";

pub struct WeiboExtractor;

pub fn is_weibo_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    host == "weibo.com"
        || host.ends_with(".weibo.com")
        || host == "weibo.cn"
        || host.ends_with(".weibo.cn")
}

pub fn extract_weibo_status_id(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw).ok()?;
    let segs: Vec<&str> = parsed.path().split('/').filter(|s| !s.is_empty()).collect();
    if segs.len() >= 2 && matches!(segs[0], "detail" | "status" | "statuses") {
        return Some(segs[1].to_string());
    }
    if segs.len() >= 2 && segs[0].chars().all(|c| c.is_ascii_digit()) {
        return Some(segs[1].to_string());
    }
    None
}

impl SiteExtractor for WeiboExtractor {
    fn name(&self) -> &'static str {
        "weibo"
    }

    fn can_handle(&self, url: &str) -> bool {
        is_weibo_url(url) && extract_weibo_status_id(url).is_some()
    }

    fn extract<'a>(&'a self, url: &'a str, ctx: &'a ExtractContext) -> ExtractFuture<'a> {
        Box::pin(async move {
            let status_id = extract_weibo_status_id(url)
                .ok_or_else(|| CoreError::InvalidUrl("无法从微博链接提取帖子 ID".to_string()))?;
            let client = build_http_client(&ctx.proxy, WEIBO_MOBILE_UA)?;
            let cookies = match ctx.resolve_cookies(url).await {
                Some(c) if !c.trim().is_empty() => Some(c),
                _ => ctx.resolve_cookies("https://weibo.com/").await,
            };

            let api_url = format!("https://m.weibo.cn/statuses/show?id={status_id}");
            let mut req = client
                .get(&api_url)
                .header("Referer", WEIBO_REFERER)
                .header("X-Requested-With", "XMLHttpRequest");
            if let Some(cookie) = cookies.as_deref() {
                req = req.header("Cookie", cookie);
            }
            let resp = req
                .send()
                .await
                .map_err(|e| CoreError::Network(format!("Weibo status API failed: {e}")))?;
            if resp.status() == reqwest::StatusCode::FORBIDDEN
                || resp.status() == reqwest::StatusCode::UNAUTHORIZED
            {
                return Err(CoreError::AuthRequired(
                    "微博需要登录后访问该内容".to_string(),
                ));
            }
            let json: Value = resp
                .json()
                .await
                .map_err(|e| CoreError::Parse(format!("Invalid Weibo status JSON: {e}")))?;
            parse_weibo_status_json(&json, &status_id, url)
        })
    }
}

pub fn parse_weibo_status_json(
    json: &Value,
    fallback_id: &str,
    webpage_url: &str,
) -> Result<MediaCollection, CoreError> {
    let data = json.get("data").unwrap_or(json);
    let id = data
        .get("id")
        .or_else(|| data.get("mid"))
        .and_then(Value::as_str)
        .unwrap_or(fallback_id)
        .to_string();
    let author = data
        .pointer("/user/screen_name")
        .and_then(Value::as_str)
        .map(str::to_string);
    let author_url = data
        .pointer("/user/id")
        .and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string())))
        .map(|uid| format!("https://weibo.com/u/{uid}"));
    let raw_text = data
        .get("raw_text")
        .or_else(|| data.get("text"))
        .and_then(Value::as_str)
        .map(strip_html_tags)
        .filter(|s| !s.is_empty());
    let title = raw_text
        .clone()
        .map(|s| s.chars().take(60).collect())
        .unwrap_or_else(|| format!("Weibo {id}"));
    let published_at = data
        .get("created_at")
        .and_then(Value::as_str)
        .map(str::to_string);

    let mut headers = HashMap::new();
    headers.insert("Referer".to_string(), WEIBO_REFERER.to_string());
    headers.insert("User-Agent".to_string(), WEIBO_MOBILE_UA.to_string());

    let mut items = Vec::new();

    // 1. Video inside page_info.media_info or urls
    if let Some(page_info) = data.get("page_info") {
        let mut video_streams = Vec::new();
        if let Some(urls) = page_info.get("urls").and_then(Value::as_object) {
            for (label_key, height_hint) in [
                ("mp4_1080p_mp4", Some(1080u32)),
                ("mp4_720p_mp4", Some(720)),
                ("mp4_hd_mp4", Some(720)),
                ("mp4_ld_mp4", Some(480)),
            ] {
                if let Some(u) = urls.get(label_key).and_then(Value::as_str).filter(|s| !s.is_empty()) {
                    video_streams.push(MediaStream {
                        id: format!("weibo-{label_key}"),
                        url: normalize_https(u),
                        audio_url: None,
                        ext: "mp4".to_string(),
                        width: None,
                        height: height_hint,
                        fps: None,
                        filesize: None,
                        duration: page_info.pointer("/media_info/duration").and_then(Value::as_f64),
                        bitrate: None,
                        label: height_hint.map(|h| format!("{h}p")).or_else(|| Some("MP4".to_string())),
                        vcodec: Some("h264".to_string()),
                        acodec: Some("aac".to_string()),
                        is_hls: false,
                        http_headers: headers.clone(),
                    });
                }
            }
        }
        if video_streams.is_empty() {
            if let Some(media_info) = page_info.get("media_info") {
                for key in ["stream_url_hd", "mp4_720p_mp4", "mp4_hd_url", "stream_url"] {
                    if let Some(u) = media_info.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()) {
                        video_streams.push(MediaStream {
                            id: format!("weibo-{key}"),
                            url: normalize_https(u),
                            audio_url: None,
                            ext: "mp4".to_string(),
                            width: None,
                            height: None,
                            fps: None,
                            filesize: None,
                            duration: media_info.get("duration").and_then(Value::as_f64),
                            bitrate: None,
                            label: Some(key.to_string()),
                            vcodec: Some("h264".to_string()),
                            acodec: Some("aac".to_string()),
                            is_hls: false,
                            http_headers: headers.clone(),
                        });
                    }
                }
            }
        }
        if !video_streams.is_empty() {
            let thumb = page_info
                .pointer("/page_pic/url")
                .and_then(Value::as_str)
                .map(normalize_https);
            items.push(MediaItem {
                index: 1,
                kind: MediaKind::Video,
                thumbnail: thumb,
                live_photo_video_url: None,
                streams: video_streams,
            });
        }
    }

    // 2. Multi-image & Live Photo list
    if let Some(pics) = data.get("pics").and_then(Value::as_array) {
        for pic in pics {
            let Some(img_url) = pic
                .pointer("/large/url")
                .or_else(|| pic.get("url"))
                .and_then(Value::as_str)
            else {
                continue;
            };
            let normalized = normalize_https(img_url);
            let live_video = pic
                .get("videoSrc")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(normalize_https);
            let kind = if live_video.is_some() {
                MediaKind::LivePhoto
            } else {
                MediaKind::Image
            };
            let width = pic
                .pointer("/large/geo/width")
                .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
                .map(|v| v as u32);
            let height = pic
                .pointer("/large/geo/height")
                .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
                .map(|v| v as u32);
            let ext = if normalized.to_ascii_lowercase().contains(".gif") {
                "gif"
            } else if normalized.to_ascii_lowercase().contains(".png") {
                "png"
            } else {
                "jpg"
            };
            items.push(MediaItem {
                index: (items.len() + 1) as u32,
                kind,
                thumbnail: Some(normalized.clone()),
                live_photo_video_url: live_video,
                streams: vec![MediaStream {
                    id: format!("weibo-pic-{}", items.len() + 1),
                    url: normalized,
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
                    http_headers: headers.clone(),
                }],
            });
        }
    }

    if items.is_empty() {
        return Err(CoreError::Parse("该微博未包含可下载的视频或图片".to_string()));
    }

    let thumbnail = items.first().and_then(|i| i.thumbnail.clone());
    Ok(MediaCollection {
        id,
        platform: "weibo".to_string(),
        title,
        author,
        webpage_url: webpage_url.to_string(),
        thumbnail,
        current_index: None,
        items,
        description: raw_text,
        published_at,
        author_url,
        subtitles: Vec::new(),
    })
}

fn normalize_https(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix("http://") {
        format!("https://{rest}")
    } else if raw.starts_with("//") {
        format!("https:{raw}")
    } else {
        raw.to_string()
    }
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_weibo_urls_and_status_ids() {
        assert!(is_weibo_url("https://weibo.com/1234567890/O1aBcDeFg"));
        assert!(is_weibo_url("https://m.weibo.cn/detail/5012345678901234"));
        assert_eq!(
            extract_weibo_status_id("https://weibo.com/1234567890/O1aBcDeFg").as_deref(),
            Some("O1aBcDeFg")
        );
        assert_eq!(
            extract_weibo_status_id("https://m.weibo.cn/detail/5012345678901234").as_deref(),
            Some("5012345678901234")
        );
    }

    #[test]
    fn parses_weibo_images_and_live_photo() {
        let payload = json!({
            "ok": 1,
            "data": {
                "id": "5012345678901234",
                "text": "今天的日落真好看<br/>#摄影#",
                "created_at": "Tue Dec 09 12:00:00 +0800 2026",
                "user": { "id": 10001, "screen_name": "摄影师小明" },
                "pics": [
                    {
                        "url": "https://wx1.sinaimg.cn/orj360/pic1.jpg",
                        "large": { "url": "https://wx1.sinaimg.cn/large/pic1.jpg", "geo": { "width": 2048, "height": 1536 } },
                        "videoSrc": "https://video.weibo.com/live/pic1.mov"
                    },
                    {
                        "large": { "url": "http://wx2.sinaimg.cn/large/pic2.jpg" }
                    }
                ]
            }
        });

        let col = parse_weibo_status_json(
            &payload,
            "5012345678901234",
            "https://m.weibo.cn/detail/5012345678901234",
        )
        .unwrap();

        assert_eq!(col.platform, "weibo");
        assert_eq!(col.author.as_deref(), Some("摄影师小明"));
        assert_eq!(col.items.len(), 2);
        assert_eq!(col.items[0].kind, MediaKind::LivePhoto);
        assert_eq!(
            col.items[0].live_photo_video_url.as_deref(),
            Some("https://video.weibo.com/live/pic1.mov")
        );
        assert_eq!(col.items[1].kind, MediaKind::Image);
        assert_eq!(col.items[1].streams[0].url, "https://wx2.sinaimg.cn/large/pic2.jpg");
    }

    #[test]
    fn parses_weibo_video_post() {
        let payload = json!({
            "data": {
                "id": "50999",
                "raw_text": "一段高清视频",
                "user": { "id": 99, "screen_name": "视频博主" },
                "page_info": {
                    "page_pic": { "url": "https://wx1.sinaimg.cn/cover.jpg" },
                    "media_info": { "duration": 35.0 },
                    "urls": {
                        "mp4_1080p_mp4": "https://f.video.weibocdn.com/1080.mp4",
                        "mp4_720p_mp4": "https://f.video.weibocdn.com/720.mp4"
                    }
                }
            }
        });
        let col = parse_weibo_status_json(&payload, "50999", "https://weibo.com/99/50999").unwrap();
        assert_eq!(col.items[0].kind, MediaKind::Video);
        assert_eq!(col.items[0].streams.len(), 2);
        assert_eq!(col.items[0].streams[0].height, Some(1080));
    }
}
