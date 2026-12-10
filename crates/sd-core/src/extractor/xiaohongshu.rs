use crate::error::CoreError;
use crate::extractor::{ExtractContext, ExtractFuture, SiteExtractor};
use crate::model::{MediaCollection, MediaItem, MediaKind, MediaStream};
use crate::transfer::build_http_client;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use url::Url;

const XHS_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const XHS_MOBILE_USER_AGENT: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";
const XHS_REFERER: &str = "https://www.xiaohongshu.com/";
const IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "avif"];

pub struct XiaohongshuExtractor;

fn is_xhs_short_host(host: &str) -> bool {
    host == "xhslink.com"
        || host.ends_with(".xhslink.com")
        || host == "xhslink.cn"
        || host.ends_with(".xhslink.cn")
}

pub fn is_xiaohongshu_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    if is_xhs_short_host(&host) {
        return true;
    }
    extract_note_id(&parsed).is_some()
}

pub fn extract_note_id(parsed: &Url) -> Option<String> {
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host != "xiaohongshu.com" && !host.ends_with(".xiaohongshu.com") {
        return None;
    }
    let segments: Vec<&str> = parsed
        .path_segments()?
        .filter(|s| !s.is_empty())
        .collect();
    match segments.as_slice() {
        ["explore", note_id] if is_hex_id(note_id) => Some((*note_id).to_string()),
        ["discovery", "item", note_id] if is_hex_id(note_id) => Some((*note_id).to_string()),
        ["user", "profile", user_id, note_id] if is_hex_id(user_id) && is_hex_id(note_id) => {
            Some((*note_id).to_string())
        }
        _ => None,
    }
}

fn is_hex_id(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_hexdigit())
}

impl SiteExtractor for XiaohongshuExtractor {
    fn name(&self) -> &'static str {
        "xiaohongshu"
    }

    fn can_handle(&self, url: &str) -> bool {
        is_xiaohongshu_url(url)
    }

    fn extract<'a>(&'a self, url: &'a str, ctx: &'a ExtractContext) -> ExtractFuture<'a> {
        Box::pin(async move {
            let resolved_url = resolve_short_link_if_needed(url, &ctx.proxy).await;
            let target_url = resolved_url.as_str();
            let cookies = ctx
                .resolve_cookies(target_url)
                .await
                .or(ctx.resolve_cookies(XHS_REFERER).await);

            // Xiaohongshu's `/discovery/item/...` share pages serve complete SSR
            // `window.__INITIAL_STATE__.noteData.data.noteData` to mobile Safari UA without
            // forcing a `/login` redirect, whereas desktop UA often redirects to `/login`.
            // Try mobile UA first for discovery links (and as fallback for explore links).
            let ua_order: [&str; 2] = if target_url.contains("/discovery/item/") {
                [XHS_MOBILE_USER_AGENT, XHS_USER_AGENT]
            } else {
                [XHS_USER_AGENT, XHS_MOBILE_USER_AGENT]
            };

            let mut last_parse_err: Option<CoreError> = None;
            for ua in ua_order {
                let client = build_http_client(&ctx.proxy, ua)?;
                let mut request = client
                    .get(target_url)
                    .header("Referer", XHS_REFERER)
                    .header(
                        "Accept",
                        "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
                    )
                    .header("Accept-Language", "zh-CN,zh;q=0.9,en;q=0.8");
                if let Some(cookie_header) = cookies.as_deref() {
                    request = request.header("Cookie", cookie_header);
                }

                if let Ok(response) = request.send().await {
                    let final_url = response.url().to_string();
                    let note_id = Url::parse(&final_url)
                        .ok()
                        .and_then(|u| extract_note_id(&u))
                        .or_else(|| Url::parse(target_url).ok().and_then(|u| extract_note_id(&u)))
                        .unwrap_or_default();
                    if response.status().is_success() {
                        if let Ok(html) = response.text().await {
                            if let Some(state) = extract_initial_state_from_html(&html) {
                                match parse_initial_state(&state, &note_id, &final_url) {
                                    Ok(collection) => return Ok(collection),
                                    Err(CoreError::AuthRequired(_)) => {}
                                    Err(err) => last_parse_err = Some(err),
                                }
                            }
                        }
                    }
                }
            }

            // Fallback: use native headless WebView to bypass JS verification / read live state.
            let script = "(() => { const s = window.__INITIAL_STATE__; if (!s) return '__SD_PENDING__'; return JSON.stringify(s); })()";
            if let Ok(raw_state) = ctx
                .bridge
                .fetch_via_webview(target_url.to_string(), script.to_string())
                .await
            {
                if let Ok(state) = serde_json::from_str::<Value>(&raw_state) {
                    let note_id = Url::parse(target_url)
                        .ok()
                        .and_then(|u| extract_note_id(&u))
                        .unwrap_or_default();
                    return parse_initial_state(&state, &note_id, target_url);
                }
            }

            if let Some(err) = last_parse_err {
                return Err(err);
            }

            Err(CoreError::AuthRequired(
                "无法读取小红书笔记内容，可能需要登录或链接中的 xsec_token 已失效".to_string(),
            ))
        })
    }
}

/// Expands `xhslink.com` / `xhslink.cn` short links via a single-hop redirect client without
/// following into `/login`, so the real `xiaohongshu.com` note URL can be requested with cookies.
async fn resolve_short_link_if_needed(raw_url: &str, proxy: &str) -> String {
    let Ok(parsed) = Url::parse(raw_url) else {
        return raw_url.to_string();
    };
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return raw_url.to_string();
    };
    if !is_xhs_short_host(&host) {
        return raw_url.to_string();
    }

    let Ok(client) = crate::transfer::build_no_redirect_http_client(proxy, XHS_USER_AGENT) else {
        return raw_url.to_string();
    };

    let mut current = raw_url.to_string();
    for _ in 0..5 {
        let Ok(resp) = client.get(&current).send().await else {
            break;
        };
        if !resp.status().is_redirection() {
            break;
        }
        let Some(loc) = resp
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
        else {
            break;
        };
        let next = match Url::parse(&current).and_then(|base| base.join(loc)) {
            Ok(joined) => joined.to_string(),
            Err(_) => loc.to_string(),
        };
        current = next;
        if let Ok(u) = Url::parse(&current) {
            if extract_note_id(&u).is_some() {
                break;
            }
        }
    }
    current
}

/// Extracts `window.__INITIAL_STATE__ = {...}` from XiaoHongShu HTML, normalizing JS `undefined`
/// literals to JSON `null` outside string literals.
pub fn extract_initial_state_from_html(html: &str) -> Option<Value> {
    let marker = "window.__INITIAL_STATE__";
    let start_pos = html.find(marker)?;
    let after_marker = &html[start_pos + marker.len()..];
    let eq_pos = after_marker.find('=')?;
    let after_eq = after_marker[eq_pos + 1..].trim_start();
    let json_slice = extract_balanced_json_object(after_eq)?;
    let normalized = replace_js_undefined_with_null(json_slice);
    serde_json::from_str::<Value>(&normalized).ok()
}

fn extract_balanced_json_object(input: &str) -> Option<&str> {
    if !input.starts_with('{') {
        return None;
    }
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (idx, ch) in input.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(&input[..=idx]);
                }
            }
            _ => {}
        }
    }
    None
}

fn replace_js_undefined_with_null(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;

    while i < bytes.len() {
        let ch = input[i..].chars().next().unwrap();
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            i += ch.len_utf8();
            continue;
        }

        if ch == '"' {
            in_string = true;
            out.push(ch);
            i += 1;
            continue;
        }

        if input[i..].starts_with("undefined") {
            let prev_is_ident = out
                .chars()
                .last()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
            let next_is_ident = input[i + "undefined".len()..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
            if !prev_is_ident && !next_is_ident {
                out.push_str("null");
                i += "undefined".len();
                continue;
            }
        }

        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

pub fn parse_initial_state(
    state: &Value,
    display_id: &str,
    webpage_url: &str,
) -> Result<MediaCollection, CoreError> {
    let note_info = find_note_info(state, display_id).ok_or_else(|| {
        CoreError::AuthRequired(
            "无法读取小红书笔记内容，可能需要登录或链接中的 xsec_token 已失效".to_string(),
        )
    })?;

    let resolved_id = note_info
        .get("noteId")
        .or_else(|| note_info.get("id"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(display_id)
        .to_string();

    let author = note_info
        .pointer("/user/nickname")
        .or_else(|| note_info.pointer("/user/nickName"))
        .and_then(Value::as_str)
        .map(str::to_string);

    let title = note_info
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .or_else(|| {
            note_info
                .get("desc")
                .and_then(Value::as_str)
                .and_then(|desc| desc.lines().map(str::trim).find(|line| !line.is_empty()))
        })
        .map(str::to_string)
        .unwrap_or_else(|| format!("XiaoHongShu note {resolved_id}"));

    let mut headers = HashMap::new();
    headers.insert("Referer".to_string(), XHS_REFERER.to_string());

    // 1. Check for video note streams first.
    let video_streams = extract_video_streams(note_info, &headers);
    if !video_streams.is_empty() {
        let thumbnail = note_info
            .get("imageList")
            .and_then(Value::as_array)
            .and_then(|imgs| imgs.first())
            .and_then(pick_image_url);
        return Ok(MediaCollection {
            id: resolved_id,
            platform: "xiaohongshu".to_string(),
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
                streams: video_streams,
            }],
            description: note_info
                .get("desc")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            ..Default::default()
        });
    }

    // 2. Otherwise extract image / Live Photo carousel.
    let mut items = Vec::new();
    let mut seen_urls = HashSet::new();

    if let Some(image_list) = note_info.get("imageList").and_then(Value::as_array) {
        for image in image_list {
            let Some(image_url) = pick_image_url(image) else {
                continue;
            };
            if !seen_urls.insert(image_url.clone()) {
                continue;
            }
            let live_video = extract_live_photo_video(image);
            let kind = if live_video.is_some() {
                MediaKind::LivePhoto
            } else {
                MediaKind::Image
            };
            let width = image.get("width").and_then(Value::as_u64).map(|v| v as u32);
            let height = image.get("height").and_then(Value::as_u64).map(|v| v as u32);

            items.push(MediaItem {
                index: (items.len() + 1) as u32,
                kind,
                thumbnail: Some(image_url.clone()),
                live_photo_video_url: live_video,
                streams: vec![MediaStream {
                    id: "image".to_string(),
                    url: image_url.clone(),
                    audio_url: None,
                    ext: detect_image_ext(&image_url),
                    width,
                    height,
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
    }

    if items.is_empty() {
        return Err(CoreError::Parse(
            "No downloadable images or video formats were found in this XiaoHongShu note"
                .to_string(),
        ));
    }

    let thumbnail = items.first().and_then(|item| item.thumbnail.clone());
    Ok(MediaCollection {
        id: resolved_id,
        platform: "xiaohongshu".to_string(),
        title,
        author,
        webpage_url: webpage_url.to_string(),
        thumbnail,
        current_index: None,
        items,
        description: note_info
            .get("desc")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        ..Default::default()
    })
}

fn find_note_info<'a>(state: &'a Value, display_id: &str) -> Option<&'a Value> {
    if !display_id.is_empty() {
        if let Some(note) = state
            .pointer(&format!("/note/noteDetailMap/{display_id}/note"))
            .filter(|v| v.as_object().is_some_and(|obj| !obj.is_empty()))
        {
            return Some(note);
        }
    }

    if let Some(map) = state.pointer("/note/noteDetailMap").and_then(Value::as_object) {
        for entry in map.values() {
            if let Some(note) = entry
                .get("note")
                .filter(|v| v.as_object().is_some_and(|obj| !obj.is_empty()))
            {
                return Some(note);
            }
        }
    }

    state
        .pointer("/noteData/data/noteData")
        .filter(|v| v.as_object().is_some_and(|obj| !obj.is_empty()))
}

fn extract_video_streams(
    note_info: &Value,
    headers: &HashMap<String, String>,
) -> Vec<MediaStream> {
    let mut streams = Vec::new();
    let mut seen_urls = HashSet::new();

    if let Some(stream_obj) = note_info
        .pointer("/video/media/stream")
        .and_then(Value::as_object)
    {
        for codec in ["h264", "h265", "av1"] {
            let Some(list) = stream_obj.get(codec).and_then(Value::as_array) else {
                continue;
            };
            for item in list {
                let raw_url = item
                    .get("masterUrl")
                    .and_then(Value::as_str)
                    .filter(|u| !u.is_empty())
                    .or_else(|| {
                        item.get("backupUrls")
                            .and_then(Value::as_array)
                            .and_then(|arr| arr.iter().find_map(Value::as_str))
                    });
                let Some(raw_url) = raw_url else {
                    continue;
                };
                let Some(url) = normalize_xhs_url(raw_url) else {
                    continue;
                };
                if !seen_urls.insert(url.clone()) {
                    continue;
                }
                let width = item.get("width").and_then(Value::as_u64).map(|v| v as u32);
                let height = item.get("height").and_then(Value::as_u64).map(|v| v as u32);
                let duration = item
                    .get("duration")
                    .and_then(Value::as_f64)
                    .map(|d| if d > 1000.0 { d / 1000.0 } else { d });
                let bitrate = item.get("videoBitrate").and_then(Value::as_f64);
                let label = match height {
                    Some(h) => format!("{h}p ({codec})"),
                    None => codec.to_string(),
                };
                streams.push(MediaStream {
                    id: format!("xhs-{codec}-{}", streams.len()),
                    url,
                    audio_url: None,
                    ext: "mp4".to_string(),
                    width,
                    height,
                    fps: item.get("fps").and_then(Value::as_f64),
                    filesize: item.get("size").and_then(Value::as_u64),
                    duration,
                    bitrate,
                    label: Some(label),
                    vcodec: Some(codec.to_string()),
                    acodec: Some("aac".to_string()),
                    is_hls: false,
                    http_headers: headers.clone(),
                });
            }
        }
    }

    if streams.is_empty() {
        if let Some(origin_key) = note_info
            .pointer("/video/consumer/originVideoKey")
            .and_then(Value::as_str)
            .filter(|key| !key.trim().is_empty())
        {
            let url = format!("https://sns-video-bd.xhscdn.com/{}", origin_key.trim_start_matches('/'));
            streams.push(MediaStream {
                id: "xhs-origin".to_string(),
                url,
                audio_url: None,
                ext: "mp4".to_string(),
                width: None,
                height: None,
                fps: None,
                filesize: None,
                duration: None,
                bitrate: None,
                label: Some("origin".to_string()),
                vcodec: Some("h264".to_string()),
                acodec: Some("aac".to_string()),
                is_hls: false,
                http_headers: headers.clone(),
            });
        }
    }

    // Prefer H.264/H.265 (native mobile Photos compatibility) sorted by resolution & bitrate.
    streams.sort_by(|a, b| {
        let a_mobile = a.vcodec.as_deref() != Some("av1");
        let b_mobile = b.vcodec.as_deref() != Some("av1");
        b_mobile
            .cmp(&a_mobile)
            .then_with(|| b.height.unwrap_or(0).cmp(&a.height.unwrap_or(0)))
            .then_with(|| {
                b.bitrate
                    .unwrap_or(0.0)
                    .partial_cmp(&a.bitrate.unwrap_or(0.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    streams
}

fn extract_live_photo_video(image: &Value) -> Option<String> {
    if !image.get("livePhoto").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    for codec in ["h264", "h265"] {
        if let Some(url) = image
            .pointer(&format!("/stream/{codec}/0/masterUrl"))
            .and_then(Value::as_str)
            .and_then(normalize_xhs_url)
        {
            return Some(url);
        }
    }
    None
}

fn pick_image_url(image: &Value) -> Option<String> {
    let mut candidates: Vec<&str> = Vec::new();
    if let Some(u) = image.get("urlDefault").and_then(Value::as_str) {
        candidates.push(u);
    }
    if let Some(info_list) = image.get("infoList").and_then(Value::as_array) {
        for scene in ["WB_DFT", "WB_PRV"] {
            for info in info_list {
                if info.get("imageScene").and_then(Value::as_str) == Some(scene) {
                    if let Some(u) = info.get("url").and_then(Value::as_str) {
                        candidates.push(u);
                    }
                }
            }
        }
    }
    if let Some(u) = image.get("url").and_then(Value::as_str) {
        candidates.push(u);
    }
    if let Some(u) = image.get("urlPre").and_then(Value::as_str) {
        candidates.push(u);
    }
    if let Some(info_list) = image.get("infoList").and_then(Value::as_array) {
        for info in info_list {
            if let Some(u) = info.get("url").and_then(Value::as_str) {
                candidates.push(u);
            }
        }
    }
    candidates.into_iter().find_map(normalize_xhs_url)
}

fn normalize_xhs_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut parsed = Url::parse(trimmed).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if parsed.scheme() == "http" && (host == "xhscdn.com" || host.ends_with(".xhscdn.com")) {
        let _ = parsed.set_scheme("https");
    }
    Some(parsed.to_string())
}

pub fn detect_image_ext(image_url: &str) -> String {
    if let Ok(parsed) = Url::parse(image_url) {
        if let Some(last) = parsed.path().rsplit('/').next() {
            if let Some((_, ext)) = last.split('!').next().unwrap_or(last).rsplit_once('.') {
                let lower = ext.to_ascii_lowercase();
                if IMAGE_EXTS.contains(&lower.as_str()) {
                    return if lower == "jpeg" { "jpg".into() } else { lower };
                }
            }
            if let Some((_, transform)) = last.split_once('!') {
                for token in transform.split('_') {
                    let lower = token.to_ascii_lowercase();
                    if IMAGE_EXTS.contains(&lower.as_str()) {
                        return if lower == "jpeg" { "jpg".into() } else { lower };
                    }
                }
            }
        }
    }
    "jpg".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE_ID: &str = "6b0ce4b9000000001802b3ed";

    #[test]
    fn recognizes_standard_profile_and_short_share_urls() {
        assert!(is_xiaohongshu_url(&format!(
            "https://www.xiaohongshu.com/discovery/item/{NOTE_ID}?xsec_token=abc"
        )));
        assert!(is_xiaohongshu_url(&format!(
            "https://www.xiaohongshu.com/user/profile/5d983816000000000101abd4/{NOTE_ID}"
        )));
        assert!(is_xiaohongshu_url("http://xhslink.com/a/test123"));
        assert!(is_xiaohongshu_url("https://xhslink.cn/o/4iOtLnCBSLK"));
        assert!(!is_xiaohongshu_url("https://example.com/explore/abc"));
    }

    #[test]
    fn extracts_initial_state_with_js_undefined_literals() {
        let html = r#"<html><script>window.__INITIAL_STATE__={"note":{"noteDetailMap":{"6b0ce4b9000000001802b3ed":{"note":{"title":"测试标题","desc":"正文","missing":undefined,"user":{"nickname":"作者A"},"imageList":[{"width":1080,"height":1440,"urlDefault":"http://sns-webpic-qc.xhscdn.com/1!nd_dft_wlteh_webp_3"}]}}}}}</script></html>"#;
        let state = extract_initial_state_from_html(html).unwrap();
        let col = parse_initial_state(
            &state,
            NOTE_ID,
            "https://www.xiaohongshu.com/explore/6b0ce4b9000000001802b3ed",
        )
        .unwrap();

        assert_eq!(col.title, "测试标题");
        assert_eq!(col.author.as_deref(), Some("作者A"));
        assert_eq!(col.items.len(), 1);
        assert_eq!(
            col.items[0].streams[0].url,
            "https://sns-webpic-qc.xhscdn.com/1!nd_dft_wlteh_webp_3"
        );
        assert_eq!(col.items[0].streams[0].ext, "webp");
        assert_eq!(
            col.items[0].streams[0]
                .http_headers
                .get("Referer")
                .map(String::as_str),
            Some(XHS_REFERER)
        );
    }

    #[test]
    fn detects_live_photo_and_video_notes() {
        let live_state = serde_json::json!({
            "note": {
                "noteDetailMap": {
                    NOTE_ID: {
                        "note": {
                            "title": "实况图测试",
                            "imageList": [
                                {
                                    "width": 1080,
                                    "height": 1440,
                                    "urlDefault": "http://sns-webpic-qc.xhscdn.com/live!nd_dft_wlteh_jpg_3",
                                    "livePhoto": true,
                                    "stream": {
                                        "h264": [{ "masterUrl": "http://sns-video-bd.xhscdn.com/live.mov" }]
                                    }
                                }
                            ]
                        }
                    }
                }
            }
        });

        let col = parse_initial_state(&live_state, NOTE_ID, "https://www.xiaohongshu.com/explore/x")
            .unwrap();
        assert_eq!(col.items[0].kind, MediaKind::LivePhoto);
        assert_eq!(
            col.items[0].live_photo_video_url.as_deref(),
            Some("https://sns-video-bd.xhscdn.com/live.mov")
        );

        let video_state = serde_json::json!({
            "note": {
                "noteDetailMap": {
                    NOTE_ID: {
                        "note": {
                            "title": "视频笔记",
                            "video": {
                                "media": {
                                    "stream": {
                                        "h264": [{ "masterUrl": "http://sns-video-bd.xhscdn.com/v1080.mp4", "height": 1080, "width": 1920, "videoBitrate": 2500 }]
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });
        let vcol =
            parse_initial_state(&video_state, NOTE_ID, "https://www.xiaohongshu.com/explore/x")
                .unwrap();
        assert_eq!(vcol.items[0].kind, MediaKind::Video);
        assert_eq!(
            vcol.items[0].streams[0].url,
            "https://sns-video-bd.xhscdn.com/v1080.mp4"
        );
    }

    #[test]
    fn returns_auth_required_when_note_detail_missing() {
        let empty = serde_json::json!({ "note": { "noteDetailMap": {} } });
        let err = parse_initial_state(&empty, NOTE_ID, "https://www.xiaohongshu.com/explore/x")
            .unwrap_err();
        assert!(matches!(err, CoreError::AuthRequired(_)));
    }
}
