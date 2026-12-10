use crate::error::CoreError;
use crate::extractor::{ExtractContext, ExtractFuture, SiteExtractor};
use crate::model::{MediaCollection, MediaItem, MediaKind, MediaStream};
use crate::transfer::build_http_client;
use serde_json::Value;
use std::collections::HashMap;
use url::Url;

const BILIBILI_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const BILIBILI_REFERER: &str = "https://www.bilibili.com/";

pub struct BilibiliExtractor;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BilibiliVideoId {
    Bvid(String),
    Aid(u64),
}

pub fn is_bilibili_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    host == "bilibili.com"
        || host.ends_with(".bilibili.com")
        || host == "b23.tv"
        || host.ends_with(".b23.tv")
}

pub fn parse_bilibili_id_and_page(raw: &str) -> Option<(BilibiliVideoId, Option<u32>)> {
    let parsed = Url::parse(raw).ok()?;
    let page = parsed
        .query_pairs()
        .find(|(k, _)| k == "p")
        .and_then(|(_, v)| v.parse::<u32>().ok())
        .filter(|&p| p >= 1);

    for seg in parsed.path().split('/').filter(|s| !s.is_empty()) {
        if seg.len() >= 10 && seg.starts_with("BV") && seg.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Some((BilibiliVideoId::Bvid(seg.to_string()), page));
        }
        if let Some(rest) = seg.strip_prefix("av").or_else(|| seg.strip_prefix("AV")) {
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(aid) = rest.parse::<u64>() {
                    return Some((BilibiliVideoId::Aid(aid), page));
                }
            }
        }
    }
    None
}

impl SiteExtractor for BilibiliExtractor {
    fn name(&self) -> &'static str {
        "bilibili"
    }

    fn can_handle(&self, url: &str) -> bool {
        is_bilibili_url(url)
    }

    fn extract<'a>(&'a self, url: &'a str, ctx: &'a ExtractContext) -> ExtractFuture<'a> {
        Box::pin(async move {
            let client = build_http_client(&ctx.proxy, BILIBILI_UA)?;
            let cookies = match ctx.resolve_cookies(url).await {
                Some(c) if !c.trim().is_empty() => Some(c),
                _ => ctx.resolve_cookies(BILIBILI_REFERER).await,
            };

            let mut canonical_url = url.to_string();
            if canonical_url.contains("b23.tv") {
                let mut req = client.get(url).header("Referer", BILIBILI_REFERER);
                if let Some(cookie) = cookies.as_deref() {
                    req = req.header("Cookie", cookie);
                }
                let resp = req
                    .send()
                    .await
                    .map_err(|e| CoreError::Network(format!("Bilibili short link redirect failed: {e}")))?;
                canonical_url = resp.url().to_string();
            }

            let (video_id, selected_page) = parse_bilibili_id_and_page(&canonical_url).ok_or_else(|| {
                CoreError::Parse("未能从 Bilibili 链接中提取有效的 BV/av 号".to_string())
            })?;

            let view_url = match &video_id {
                BilibiliVideoId::Bvid(bvid) => {
                    format!("https://api.bilibili.com/x/web-interface/view?bvid={bvid}")
                }
                BilibiliVideoId::Aid(aid) => {
                    format!("https://api.bilibili.com/x/web-interface/view?aid={aid}")
                }
            };

            let mut view_req = client.get(&view_url).header("Referer", BILIBILI_REFERER);
            if let Some(cookie) = cookies.as_deref() {
                view_req = view_req.header("Cookie", cookie);
            }
            let view_resp = view_req
                .send()
                .await
                .map_err(|e| CoreError::Network(format!("Bilibili view API failed: {e}")))?;
            let view_json: Value = view_resp
                .json()
                .await
                .map_err(|e| CoreError::Parse(format!("Invalid Bilibili view JSON: {e}")))?;

            let code = view_json.get("code").and_then(Value::as_i64).unwrap_or(-1);
            if code != 0 {
                let msg = view_json
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("Bilibili API returned an error");
                if code == -101 || code == -403 {
                    return Err(CoreError::AuthRequired(format!("Bilibili 需要登录访问: {msg}")));
                }
                return Err(CoreError::Parse(format!("Bilibili API error ({code}): {msg}")));
            }

            let data = view_json
                .get("data")
                .ok_or_else(|| CoreError::Parse("Missing Bilibili view data".to_string()))?;
            let bvid = data
                .get("bvid")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| match &video_id {
                    BilibiliVideoId::Bvid(b) => b.clone(),
                    BilibiliVideoId::Aid(a) => format!("av{a}"),
                });

            let pages = data.get("pages").and_then(Value::as_array);
            let target_page_idx = selected_page.unwrap_or(1) as usize;
            let cid = pages
                .and_then(|arr| arr.get(target_page_idx.saturating_sub(1)).or_else(|| arr.first()))
                .and_then(|p| p.get("cid"))
                .and_then(Value::as_u64)
                .or_else(|| data.get("cid").and_then(Value::as_u64))
                .ok_or_else(|| CoreError::Parse("Missing Bilibili video cid".to_string()))?;

            let play_url = format!(
                "https://api.bilibili.com/x/player/playurl?bvid={bvid}&cid={cid}&qn=120&fnval=4048&fourk=1"
            );
            let mut play_req = client.get(&play_url).header("Referer", BILIBILI_REFERER);
            if let Some(cookie) = cookies.as_deref() {
                play_req = play_req.header("Cookie", cookie);
            }
            let play_resp = play_req
                .send()
                .await
                .map_err(|e| CoreError::Network(format!("Bilibili playurl API failed: {e}")))?;
            let play_json: Value = play_resp
                .json()
                .await
                .map_err(|e| CoreError::Parse(format!("Invalid Bilibili playurl JSON: {e}")))?;

            parse_bilibili_payload(&view_json, &play_json, &canonical_url, selected_page)
        })
    }
}

pub fn bilibili_headers() -> HashMap<String, String> {
    let mut headers = HashMap::new();
    headers.insert("Referer".to_string(), BILIBILI_REFERER.to_string());
    headers.insert("User-Agent".to_string(), BILIBILI_UA.to_string());
    headers
}

pub fn parse_bilibili_payload(
    view_json: &Value,
    play_json: &Value,
    webpage_url: &str,
    selected_page: Option<u32>,
) -> Result<MediaCollection, CoreError> {
    let data = view_json
        .get("data")
        .ok_or_else(|| CoreError::Parse("Missing Bilibili view data".to_string()))?;

    let bvid = data
        .get("bvid")
        .and_then(Value::as_str)
        .unwrap_or("bilibili")
        .to_string();
    let title = data
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Bilibili Video")
        .to_string();
    let author = data
        .pointer("/owner/name")
        .and_then(Value::as_str)
        .map(str::to_string);
    let author_url = data
        .pointer("/owner/mid")
        .and_then(Value::as_u64)
        .map(|mid| format!("https://space.bilibili.com/{mid}"));
    let description = data
        .get("desc")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let published_at = data
        .get("pubdate")
        .and_then(Value::as_u64)
        .map(|ts| ts.to_string());
    let thumbnail = data
        .get("pic")
        .and_then(Value::as_str)
        .map(normalize_https_url);
    let duration = data.get("duration").and_then(Value::as_f64);

    let play_data = play_json
        .get("data")
        .ok_or_else(|| CoreError::Parse("Missing Bilibili playurl data".to_string()))?;
    let headers = bilibili_headers();
    let mut streams = Vec::new();
    let mut best_audio_url: Option<String> = None;
    let mut best_audio_stream: Option<MediaStream> = None;

    if let Some(dash) = play_data.get("dash") {
        if let Some(audios) = dash.get("audio").and_then(Value::as_array) {
            let mut sorted_audios: Vec<&Value> = audios.iter().collect();
            sorted_audios.sort_by(|a, b| {
                let ba = a.get("bandwidth").and_then(Value::as_u64).unwrap_or(0);
                let bb = b.get("bandwidth").and_then(Value::as_u64).unwrap_or(0);
                bb.cmp(&ba)
            });
            if let Some(top_audio) = sorted_audios.first() {
                if let Some(url) = pick_dash_url(top_audio) {
                    best_audio_url = Some(url.clone());
                    let bw = top_audio.get("bandwidth").and_then(Value::as_f64);
                    let codec = top_audio
                        .get("codecs")
                        .and_then(Value::as_str)
                        .unwrap_or("mp4a.40.2")
                        .to_string();
                    best_audio_stream = Some(MediaStream {
                        id: format!(
                            "bili-audio-{}",
                            top_audio.get("id").and_then(Value::as_u64).unwrap_or(30280)
                        ),
                        url,
                        audio_url: None,
                        ext: "m4a".to_string(),
                        width: None,
                        height: None,
                        fps: None,
                        filesize: None,
                        duration,
                        bitrate: bw.map(|b| b / 1000.0),
                        label: Some("纯音频 M4A".to_string()),
                        vcodec: None,
                        acodec: Some(codec),
                        is_hls: false,
                        http_headers: headers.clone(),
                    });
                }
            }
        }

        if let Some(videos) = dash.get("video").and_then(Value::as_array) {
            let mut sorted_videos: Vec<&Value> = videos.iter().collect();
            sorted_videos.sort_by(|a, b| {
                let ha = a.get("height").and_then(Value::as_u64).unwrap_or(0);
                let hb = b.get("height").and_then(Value::as_u64).unwrap_or(0);
                let avc_a = is_avc_codec(a) as u8;
                let avc_b = is_avc_codec(b) as u8;
                hb.cmp(&ha).then_with(|| avc_b.cmp(&avc_a))
            });

            for video in sorted_videos {
                let Some(url) = pick_dash_url(video) else {
                    continue;
                };
                let width = video.get("width").and_then(Value::as_u64).map(|v| v as u32);
                let height = video.get("height").and_then(Value::as_u64).map(|v| v as u32);
                let qn = video.get("id").and_then(Value::as_u64).unwrap_or(0);
                let vcodec = video
                    .get("codecs")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let bw = video.get("bandwidth").and_then(Value::as_f64);
                let fps = video
                    .get("frameRate")
                    .or_else(|| video.get("frame_rate"))
                    .and_then(Value::as_str)
                    .and_then(|s| s.parse::<f64>().ok());
                let codec_tag = if is_avc_codec(video) {
                    "H.264"
                } else if vcodec
                    .as_deref()
                    .is_some_and(|c| c.starts_with("hev") || c.starts_with("hvc"))
                {
                    "HEVC"
                } else if vcodec.as_deref().is_some_and(|c| c.starts_with("av01")) {
                    "AV1"
                } else {
                    "DASH"
                };
                let label = height
                    .map(|h| format!("{h}p ({codec_tag})"))
                    .unwrap_or_else(|| format!("qn-{qn} ({codec_tag})"));

                streams.push(MediaStream {
                    id: format!("bili-dash-{qn}-{codec_tag}"),
                    url,
                    audio_url: best_audio_url.clone(),
                    ext: "mp4".to_string(),
                    width,
                    height,
                    fps,
                    filesize: None,
                    duration,
                    bitrate: bw.map(|b| b / 1000.0),
                    label: Some(label),
                    vcodec,
                    acodec: best_audio_url.as_ref().map(|_| "aac".to_string()),
                    is_hls: false,
                    http_headers: headers.clone(),
                });
            }
        }
    }

    if streams.is_empty() {
        if let Some(durl) = play_data.get("durl").and_then(Value::as_array) {
            if let Some(first) = durl.first() {
                if let Some(url) = first.get("url").and_then(Value::as_str) {
                    streams.push(MediaStream {
                        id: "bili-durl".to_string(),
                        url: normalize_https_url(url),
                        audio_url: None,
                        ext: "mp4".to_string(),
                        width: None,
                        height: None,
                        fps: None,
                        filesize: first.get("size").and_then(Value::as_u64),
                        duration,
                        bitrate: None,
                        label: Some("MP4 直链".to_string()),
                        vcodec: Some("h264".to_string()),
                        acodec: Some("aac".to_string()),
                        is_hls: false,
                        http_headers: headers.clone(),
                    });
                }
            }
        }
    }

    if streams.is_empty() {
        return Err(CoreError::Parse(
            "Bilibili 响应中未找到可下载的音视频流".to_string(),
        ));
    }

    let mut items = vec![MediaItem {
        index: selected_page.unwrap_or(1),
        kind: MediaKind::Video,
        thumbnail: thumbnail.clone(),
        live_photo_video_url: None,
        streams,
    }];

    if let Some(audio_stream) = best_audio_stream {
        items.push(MediaItem {
            index: (items.len() + 1) as u32,
            kind: MediaKind::Audio,
            thumbnail: thumbnail.clone(),
            live_photo_video_url: None,
            streams: vec![audio_stream],
        });
    }

    Ok(MediaCollection {
        id: bvid,
        platform: "bilibili".to_string(),
        title,
        author,
        webpage_url: webpage_url.to_string(),
        thumbnail,
        current_index: Some(1),
        items,
        description,
        published_at,
        author_url,
        subtitles: Vec::new(),
    })
}

fn pick_dash_url(node: &Value) -> Option<String> {
    node.get("baseUrl")
        .or_else(|| node.get("base_url"))
        .and_then(Value::as_str)
        .or_else(|| {
            node.get("backupUrl")
                .or_else(|| node.get("backup_url"))
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(Value::as_str)
        })
        .map(normalize_https_url)
}

fn is_avc_codec(node: &Value) -> bool {
    node.get("codecs")
        .and_then(Value::as_str)
        .is_some_and(|c| c.starts_with("avc"))
}

fn normalize_https_url(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix("http://") {
        format!("https://{rest}")
    } else if raw.starts_with("//") {
        format!("https:{raw}")
    } else {
        raw.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_bvid_aid_and_page_number() {
        assert!(is_bilibili_url("https://www.bilibili.com/video/BV1xx411c7mD?p=2"));
        assert!(is_bilibili_url("https://b23.tv/abcXYZ"));
        assert!(!is_bilibili_url("https://www.youtube.com/watch?v=123"));

        assert_eq!(
            parse_bilibili_id_and_page("https://www.bilibili.com/video/BV1xx411c7mD/?p=3"),
            Some((BilibiliVideoId::Bvid("BV1xx411c7mD".to_string()), Some(3)))
        );
        assert_eq!(
            parse_bilibili_id_and_page("https://m.bilibili.com/video/av170001"),
            Some((BilibiliVideoId::Aid(170001), None))
        );
    }

    #[test]
    fn extracts_dash_video_and_audio_streams() {
        let view = json!({
            "code": 0,
            "data": {
                "bvid": "BV1xx411c7mD",
                "title": "Rust 核心测试视频",
                "desc": "视频简介内容",
                "pic": "http://i0.hdslb.com/bfs/archive/cover.jpg",
                "duration": 185,
                "pubdate": 1700000000,
                "owner": { "mid": 12345, "name": "测试UP主" },
                "pages": [{ "cid": 999888, "page": 1 }]
            }
        });
        let play = json!({
            "code": 0,
            "data": {
                "dash": {
                    "video": [
                        {
                            "id": 80,
                            "baseUrl": "https://upos.bilivideo.com/v1080_hevc.m4s",
                            "width": 1920,
                            "height": 1080,
                            "codecs": "hev1.1.6.L120.90",
                            "bandwidth": 3000000,
                            "frameRate": "60"
                        },
                        {
                            "id": 80,
                            "baseUrl": "https://upos.bilivideo.com/v1080_avc.m4s",
                            "width": 1920,
                            "height": 1080,
                            "codecs": "avc1.640028",
                            "bandwidth": 2800000,
                            "frameRate": "30"
                        }
                    ],
                    "audio": [
                        {
                            "id": 30280,
                            "baseUrl": "https://upos.bilivideo.com/a192.m4s",
                            "codecs": "mp4a.40.2",
                            "bandwidth": 192000
                        }
                    ]
                }
            }
        });

        let col = parse_bilibili_payload(
            &view,
            &play,
            "https://www.bilibili.com/video/BV1xx411c7mD",
            None,
        )
        .unwrap();

        assert_eq!(col.platform, "bilibili");
        assert_eq!(col.title, "Rust 核心测试视频");
        assert_eq!(col.author.as_deref(), Some("测试UP主"));
        assert_eq!(col.description.as_deref(), Some("视频简介内容"));
        assert_eq!(col.items.len(), 2);
        assert_eq!(col.items[0].kind, MediaKind::Video);
        assert_eq!(col.items[0].streams[0].label.as_deref(), Some("1080p (H.264)"));
        assert_eq!(
            col.items[0].streams[0].audio_url.as_deref(),
            Some("https://upos.bilivideo.com/a192.m4s")
        );
        assert_eq!(col.items[1].kind, MediaKind::Audio);
    }

    #[test]
    fn falls_back_to_durl_progressive_stream() {
        let view = json!({
            "code": 0,
            "data": {
                "bvid": "BV1fallback01",
                "title": "Durl Fallback",
                "duration": 42,
                "owner": { "mid": 1, "name": "UP" }
            }
        });
        let play = json!({
            "code": 0,
            "data": {
                "durl": [{ "url": "http://upos.bilivideo.com/video.mp4", "size": 1024000 }]
            }
        });
        let col = parse_bilibili_payload(&view, &play, "https://www.bilibili.com/video/BV1fallback01", None).unwrap();
        assert_eq!(col.items[0].streams[0].url, "https://upos.bilivideo.com/video.mp4");
        assert_eq!(col.items[0].streams[0].filesize, Some(1024000));
    }
}
