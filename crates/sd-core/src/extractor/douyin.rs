use crate::error::CoreError;
use crate::extractor::{ExtractContext, ExtractFuture, SiteExtractor};
use crate::model::{MediaCollection, MediaItem, MediaKind, MediaStream};
use crate::transfer::build_http_client;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use url::Url;

const DOUYIN_REFERER: &str = "https://www.iesdouyin.com/";
const DOUYIN_MOBILE_UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";

const DOUYIN_WEBVIEW_SCRIPT: &str = r#"(function(){
  try {
    if (window.__SD_AWEME_JSON__) {
      return window.__SD_AWEME_JSON__;
    }
    if (window._ROUTER_DATA && window._ROUTER_DATA.loaderData) {
      const ld = window._ROUTER_DATA.loaderData;
      for (const k of Object.keys(ld)) {
        const entry = ld[k];
        if (entry && entry.videoInfoRes && entry.videoInfoRes.item_list && entry.videoInfoRes.item_list.length) {
          return JSON.stringify({ aweme_detail: entry.videoInfoRes.item_list[0] });
        }
      }
    }
    const renderEl = document.querySelector('#RENDER_DATA');
    if (renderEl && renderEl.textContent) {
      try {
        const decoded = JSON.parse(decodeURIComponent(renderEl.textContent));
        for (const v of Object.values(decoded)) {
          if (v && v.aweme && v.aweme.detail) {
            return JSON.stringify({ aweme_detail: v.aweme.detail });
          }
        }
      } catch (e) {}
    }
    const videoEl = document.querySelector('video');
    let videoUrl = null;
    if (videoEl) {
      videoUrl = videoEl.currentSrc || videoEl.src || null;
      if (!videoUrl) {
        const srcEl = videoEl.querySelector('source');
        if (srcEl) videoUrl = srcEl.src || null;
      }
    }
    if (!videoUrl && window.__SD_CAPTURED_MEDIA__) {
      videoUrl = window.__SD_CAPTURED_MEDIA__;
    }
    if (!videoUrl && typeof performance !== 'undefined' && performance.getEntriesByType) {
      const res = performance.getEntriesByType('resource')
        .map(r => r.name)
        .find(n => n && !n.includes('douyinstatic.com') && !n.includes('uuu_265') && (n.includes('douyinvod.com') || n.includes('/aweme/v1/play')));
      if (res) videoUrl = res;
    }
    if (videoUrl && (videoUrl.includes('douyinstatic.com') || videoUrl.includes('uuu_265') || videoUrl.startsWith('blob:'))) {
      videoUrl = null;
    }
    const descEl = document.querySelector('[data-e2e="video-desc"], .desc');
    const title = (descEl && descEl.innerText ? descEl.innerText.trim() : '') || document.title || '';
    if (videoUrl) {
      return JSON.stringify({ fallbackVideo: videoUrl, title });
    }
    return "__SD_PENDING__";
  } catch (e) {
    return "__SD_PENDING__";
  }
})()"#;

pub struct DouyinExtractor;

pub fn is_douyin_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    host == "douyin.com"
        || host.ends_with(".douyin.com")
        || host == "iesdouyin.com"
        || host.ends_with(".iesdouyin.com")
}

pub fn extract_aweme_id(parsed: &Url) -> Option<String> {
    if let Some((_, modal_id)) = parsed.query_pairs().find(|(k, _)| k == "modal_id") {
        if is_digits(&modal_id) {
            return Some(modal_id.into_owned());
        }
    }
    let segments: Vec<&str> = parsed
        .path_segments()?
        .filter(|s| !s.is_empty())
        .collect();
    for window in segments.windows(2) {
        if matches!(window[0], "video" | "note" | "slides") && is_digits(window[1]) {
            return Some(window[1].to_string());
        }
    }
    None
}

fn is_digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
}

impl SiteExtractor for DouyinExtractor {
    fn name(&self) -> &'static str {
        "douyin"
    }

    fn can_handle(&self, url: &str) -> bool {
        is_douyin_url(url)
    }

    fn extract<'a>(&'a self, url: &'a str, ctx: &'a ExtractContext) -> ExtractFuture<'a> {
        Box::pin(async move {
            let client = build_http_client(&ctx.proxy, DOUYIN_MOBILE_UA)?;
            let mut cookies = ctx.resolve_cookies(url).await;
            let has_douyin_session = cookies.as_deref().is_some_and(|c| {
                c.contains("sessionid=") || c.contains("sessionid_ss=")
            });
            if !has_douyin_session {
                if let Some(web_cookies) = ctx.resolve_cookies("https://www.douyin.com/").await {
                    if web_cookies.contains("sessionid=")
                        || web_cookies.contains("sessionid_ss=")
                        || cookies.is_none()
                    {
                        cookies = Some(web_cookies);
                    }
                }
            }

            // Resolve short links (e.g. v.douyin.com/...) using mobile UA so we get the signed share URL.
            let mut canonical_url = url.to_string();
            let mut aweme_id = Url::parse(url).ok().and_then(|u| extract_aweme_id(&u));

            if aweme_id.is_none() {
                let mut req = client.get(url);
                if let Some(cookie_header) = cookies.as_deref() {
                    req = req.header("Cookie", cookie_header);
                }
                if let Ok(resp) = req.send().await {
                    canonical_url = resp.url().to_string();
                    aweme_id = Url::parse(&canonical_url).ok().and_then(|u| extract_aweme_id(&u));
                }
            }

            let Some(aweme_id) = aweme_id else {
                return Err(CoreError::InvalidUrl(
                    "无法从该抖音链接中识别作品 ID".to_string(),
                ));
            };

            // 1. Try direct web detail API when authenticated/signed cookies are present.
            if let Some(cookie_header) = cookies.as_deref() {
                let api_url = format!(
                    "https://www.douyin.com/aweme/v1/web/aweme/detail/?aweme_id={aweme_id}&aid=6383&device_platform=webapp"
                );
                if let Ok(resp) = client
                    .get(&api_url)
                    .header("Referer", &canonical_url)
                    .header("Cookie", cookie_header)
                    .send()
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(json) = resp.json::<Value>().await {
                            if let Ok(collection) =
                                parse_aweme_detail(&json, &aweme_id, &canonical_url)
                            {
                                return Ok(collection);
                            }
                        }
                    }
                }
            }

            // 2. Native WebView hydration fallback: load desktop Douyin page so its web player
            // runs Argus signing and mounts the real `<video>` stream / note images.
            let is_note = canonical_url.contains("/note/") || canonical_url.contains("/slides/");
            let web_url = if is_note {
                format!("https://www.douyin.com/note/{aweme_id}")
            } else {
                format!("https://www.douyin.com/video/{aweme_id}")
            };

            if let Ok(raw) = ctx
                .bridge
                .fetch_via_webview(web_url.clone(), DOUYIN_WEBVIEW_SCRIPT.to_string())
                .await
            {
                if let Ok(json) = serde_json::from_str::<Value>(&raw) {
                    if let Ok(collection) = parse_aweme_detail(&json, &aweme_id, &canonical_url) {
                        return Ok(collection);
                    }
                    if let Ok(collection) =
                        parse_webview_fallback(&json, &aweme_id, &canonical_url)
                    {
                        return Ok(collection);
                    }
                }
            }

            Err(CoreError::AuthRequired(
                "无法解析该抖音作品，请先在「账号与设置 → 登录抖音」中完成一次验证后重试"
                    .to_string(),
            ))
        })
    }
}

pub fn parse_aweme_detail(
    json: &Value,
    aweme_id: &str,
    webpage_url: &str,
) -> Result<MediaCollection, CoreError> {
    if let Some(status_code) = json.get("status_code").and_then(Value::as_i64) {
        if status_code != 0 {
            return Err(CoreError::Parse(format!(
                "Douyin returned status {status_code}"
            )));
        }
    }

    let detail = json
        .get("aweme_detail")
        .filter(|v| v.as_object().is_some_and(|o| !o.is_empty()))
        .ok_or_else(|| CoreError::Parse("Missing aweme_detail in Douyin response".to_string()))?;

    let author = detail
        .pointer("/author/nickname")
        .and_then(Value::as_str)
        .map(str::to_string);
    let title = detail
        .get("desc")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("Douyin {aweme_id}"));

    let headers = douyin_headers();

    // 1. Check for image/slides note first.
    let images = detail
        .get("images")
        .and_then(Value::as_array)
        .or_else(|| detail.pointer("/image_post_info/images").and_then(Value::as_array));

    if let Some(images) = images.filter(|list| !list.is_empty()) {
        let mut items = Vec::new();
        for image in images {
            let Some(image_url) = image
                .get("url_list")
                .and_then(Value::as_array)
                .and_then(|arr| arr.iter().find_map(Value::as_str))
                .and_then(normalize_douyin_url)
            else {
                continue;
            };
            let live_video = image
                .pointer("/video/play_addr/url_list/0")
                .and_then(Value::as_str)
                .and_then(normalize_douyin_video_url);
            let ext = detect_ext(&image_url, "webp");
            items.push(MediaItem {
                index: (items.len() + 1) as u32,
                kind: if live_video.is_some() {
                    MediaKind::LivePhoto
                } else {
                    MediaKind::Image
                },
                thumbnail: Some(image_url.clone()),
                live_photo_video_url: live_video,
                streams: vec![MediaStream {
                    id: "image".to_string(),
                    url: image_url,
                    audio_url: None,
                    ext,
                    width: image.get("width").and_then(Value::as_u64).map(|v| v as u32),
                    height: image.get("height").and_then(Value::as_u64).map(|v| v as u32),
                    fps: None,
                    filesize: None,
                    duration: None,
                    bitrate: None,
                    label: Some("image".to_string()),
                    vcodec: None,
                    acodec: None,
                    is_hls: false,
                    http_headers: headers.clone(),
                }],
            });
        }
        if !items.is_empty() {
            let thumbnail = items.first().and_then(|item| item.thumbnail.clone());
            return Ok(MediaCollection {
                id: aweme_id.to_string(),
                platform: "douyin".to_string(),
                title,
                author,
                webpage_url: webpage_url.to_string(),
                thumbnail,
                current_index: None,
                items,
                ..Default::default()
            });
        }
    }

    // 2. Otherwise extract video streams (watermark-free `play` URL preferred).
    let thumbnail = detail
        .pointer("/video/cover/url_list/0")
        .and_then(Value::as_str)
        .and_then(normalize_douyin_url);
    let duration = detail
        .pointer("/video/duration")
        .and_then(Value::as_f64)
        .map(|ms| if ms > 1000.0 { ms / 1000.0 } else { ms });

    let mut streams = Vec::new();
    if let Some(bit_rates) = detail.pointer("/video/bit_rate").and_then(Value::as_array) {
        for (idx, br) in bit_rates.iter().enumerate() {
            let Some(play_url) = br
                .pointer("/play_addr/url_list/0")
                .and_then(Value::as_str)
                .and_then(normalize_douyin_video_url)
            else {
                continue;
            };
            let width = br
                .pointer("/play_addr/width")
                .and_then(Value::as_u64)
                .map(|v| v as u32);
            let height = br
                .pointer("/play_addr/height")
                .and_then(Value::as_u64)
                .map(|v| v as u32);
            let bitrate = br.get("bit_rate").and_then(Value::as_f64);
            let label = br
                .get("gear_name")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| height.map(|h| format!("{h}p")));
            streams.push(MediaStream {
                id: format!("douyin-{idx}"),
                url: play_url,
                audio_url: None,
                ext: "mp4".to_string(),
                width,
                height,
                fps: br.get("FPS").and_then(Value::as_f64),
                filesize: br.pointer("/play_addr/data_size").and_then(Value::as_u64),
                duration,
                bitrate,
                label,
                vcodec: Some("h264".to_string()),
                acodec: Some("aac".to_string()),
                is_hls: false,
                http_headers: headers.clone(),
            });
        }
    }

    if streams.is_empty() {
        if let Some(play_url) = detail
            .pointer("/video/play_addr/url_list/0")
            .and_then(Value::as_str)
            .and_then(normalize_douyin_video_url)
        {
            streams.push(MediaStream {
                id: "douyin-default".to_string(),
                url: play_url,
                audio_url: None,
                ext: "mp4".to_string(),
                width: detail
                    .pointer("/video/width")
                    .and_then(Value::as_u64)
                    .map(|v| v as u32),
                height: detail
                    .pointer("/video/height")
                    .and_then(Value::as_u64)
                    .map(|v| v as u32),
                fps: None,
                filesize: None,
                duration,
                bitrate: None,
                label: Some("无水印视频".to_string()),
                vcodec: Some("h264".to_string()),
                acodec: Some("aac".to_string()),
                is_hls: false,
                http_headers: headers,
            });
        }
    }

    if streams.is_empty() {
        return Err(CoreError::Parse(
            "No downloadable video or image media found in this Douyin item".to_string(),
        ));
    }

    streams.sort_by(|a, b| {
        b.bitrate
            .unwrap_or(0.0)
            .partial_cmp(&a.bitrate.unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    Ok(MediaCollection {
        id: aweme_id.to_string(),
        platform: "douyin".to_string(),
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
        ..Default::default()
    })
}

fn parse_webview_fallback(
    json: &Value,
    aweme_id: &str,
    webpage_url: &str,
) -> Result<MediaCollection, CoreError> {
    let headers = douyin_headers();
    let title = json
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty() && *t != "抖音")
        .map(str::to_string)
        .unwrap_or_else(|| format!("Douyin {aweme_id}"));

    if let Some(video_url) = json
        .get("fallbackVideo")
        .and_then(Value::as_str)
        .and_then(normalize_douyin_video_url)
    {
        return Ok(MediaCollection {
            id: aweme_id.to_string(),
            platform: "douyin".to_string(),
            title,
            author: None,
            webpage_url: webpage_url.to_string(),
            thumbnail: None,
            current_index: None,
            items: vec![MediaItem {
                index: 1,
                kind: MediaKind::Video,
                thumbnail: None,
                live_photo_video_url: None,
                streams: vec![MediaStream {
                    id: "douyin-webview".to_string(),
                    url: video_url,
                    audio_url: None,
                    ext: "mp4".to_string(),
                    width: None,
                    height: None,
                    fps: None,
                    filesize: None,
                    duration: None,
                    bitrate: None,
                    label: Some("高清视频".to_string()),
                    vcodec: Some("h264".to_string()),
                    acodec: Some("aac".to_string()),
                    is_hls: false,
                    http_headers: headers,
                }],
            }],
            ..Default::default()
        });
    }

    if let Some(imgs) = json.get("fallbackImages").and_then(Value::as_array) {
        let mut items = Vec::new();
        let mut seen = HashSet::new();
        for img in imgs.iter().filter_map(Value::as_str) {
            let Some(url) = normalize_douyin_url(img) else {
                continue;
            };
            if !seen.insert(url.clone()) {
                continue;
            }
            items.push(MediaItem {
                index: (items.len() + 1) as u32,
                kind: MediaKind::Image,
                thumbnail: Some(url.clone()),
                live_photo_video_url: None,
                streams: vec![MediaStream {
                    id: "image".to_string(),
                    url: url.clone(),
                    audio_url: None,
                    ext: detect_ext(&url, "webp"),
                    width: None,
                    height: None,
                    fps: None,
                    filesize: None,
                    duration: None,
                    bitrate: None,
                    label: Some("image".to_string()),
                    vcodec: None,
                    acodec: None,
                    is_hls: false,
                    http_headers: headers.clone(),
                }],
            });
        }
        if !items.is_empty() {
            let thumbnail = items.first().and_then(|i| i.thumbnail.clone());
            return Ok(MediaCollection {
                id: aweme_id.to_string(),
                platform: "douyin".to_string(),
                title,
                author: None,
                webpage_url: webpage_url.to_string(),
                thumbnail,
                current_index: None,
                items,
                ..Default::default()
            });
        }
    }

    Err(CoreError::Parse("No fallback media from WebView".to_string()))
}

fn douyin_headers() -> HashMap<String, String> {
    let mut headers = HashMap::new();
    headers.insert("Referer".to_string(), DOUYIN_REFERER.to_string());
    headers.insert("User-Agent".to_string(), DOUYIN_MOBILE_UA.to_string());
    headers
}

fn normalize_douyin_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("//") {
        return Some(format!("https:{trimmed}"));
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return Some(trimmed.to_string());
    }
    None
}

fn normalize_douyin_video_url(raw: &str) -> Option<String> {
    let normalized = normalize_douyin_url(raw)?;
    Some(normalized.replace("/playwm/", "/play/"))
}

fn detect_ext(url: &str, default_ext: &str) -> String {
    if let Ok(parsed) = Url::parse(url) {
        if let Some(ext) = parsed
            .path()
            .rsplit('/')
            .next()
            .and_then(|file| file.rsplit_once('.'))
            .map(|(_, ext)| ext.to_ascii_lowercase())
        {
            if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif" | "avif") {
                return if ext == "jpeg" { "jpg".into() } else { ext };
            }
        }
    }
    default_ext.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_aweme_id_from_note_video_share_and_modal_urls() {
        let u1 = Url::parse("https://www.douyin.com/note/7381234567890123456").unwrap();
        assert_eq!(extract_aweme_id(&u1).as_deref(), Some("7381234567890123456"));

        let u2 = Url::parse("https://www.douyin.com/user/abc?modal_id=7381234567890123456").unwrap();
        assert_eq!(extract_aweme_id(&u2).as_deref(), Some("7381234567890123456"));

        let u3 = Url::parse("https://www.iesdouyin.com/share/video/7707856835110346131/?region=CN").unwrap();
        assert_eq!(extract_aweme_id(&u3).as_deref(), Some("7707856835110346131"));
    }

    #[test]
    fn converts_playwm_to_watermark_free_play_url() {
        assert_eq!(
            normalize_douyin_video_url("https://aweme.snssdk.com/aweme/v1/playwm/?video_id=abc").as_deref(),
            Some("https://aweme.snssdk.com/aweme/v1/play/?video_id=abc")
        );
    }

    #[test]
    fn parses_douyin_note_images_and_video() {
        let note_json = serde_json::json!({
            "status_code": 0,
            "aweme_detail": {
                "desc": "抖音图文",
                "author": { "nickname": "创作者" },
                "images": [
                    { "width": 1080, "height": 1440, "url_list": ["https://p3.douyinpic.com/img1.webp"] },
                    { "width": 1080, "height": 1440, "url_list": ["https://p3.douyinpic.com/img2.jpeg"] }
                ]
            }
        });
        let col = parse_aweme_detail(&note_json, "123", "https://www.douyin.com/note/123").unwrap();
        assert_eq!(col.items.len(), 2);
        assert_eq!(col.items[0].streams[0].ext, "webp");
        assert_eq!(col.items[1].streams[0].ext, "jpg");

        let video_json = serde_json::json!({
            "status_code": 0,
            "aweme_detail": {
                "desc": "抖音视频",
                "author": { "nickname": "创作者" },
                "video": {
                    "duration": 15000,
                    "bit_rate": [
                        { "gear_name": "720p", "bit_rate": 1000, "play_addr": { "width": 720, "height": 1280, "url_list": ["https://v.douyin.com/720.mp4"] } },
                        { "gear_name": "1080p", "bit_rate": 2500, "play_addr": { "width": 1080, "height": 1920, "url_list": ["https://v.douyin.com/1080.mp4"] } }
                    ]
                }
            }
        });
        let vcol = parse_aweme_detail(&video_json, "456", "https://www.douyin.com/video/456").unwrap();
        assert_eq!(vcol.items[0].kind, MediaKind::Video);
        assert_eq!(vcol.items[0].streams[0].label.as_deref(), Some("1080p"));
    }
}
