use crate::error::CoreError;
use crate::extractor::{ExtractContext, ExtractFuture, SiteExtractor};
use crate::model::{MediaCollection, MediaItem, MediaKind, MediaStream, SubtitleTrack};
use crate::transfer::build_http_client;
use serde_json::{json, Value};
use std::collections::HashMap;
use url::Url;

const YT_ANDROID_UA: &str = "com.google.android.youtube/19.44.38 (Linux; U; Android 14) gzip";
const YT_INNERTUBE_URL: &str = "https://www.youtube.com/youtubei/v1/player?prettyPrint=false";

pub struct YoutubeExtractor;

pub fn is_youtube_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    host == "youtube.com"
        || host.ends_with(".youtube.com")
        || host == "youtu.be"
        || host.ends_with(".youtu.be")
}

pub fn extract_youtube_video_id(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host == "youtu.be" || host.ends_with(".youtu.be") {
        let seg = parsed.path().split('/').find(|s| !s.is_empty())?;
        return valid_video_id(seg);
    }
    if let Some((_, v)) = parsed.query_pairs().find(|(k, _)| k == "v") {
        if let Some(id) = valid_video_id(&v) {
            return Some(id);
        }
    }
    let segments: Vec<&str> = parsed.path().split('/').filter(|s| !s.is_empty()).collect();
    if segments.len() >= 2 && matches!(segments[0], "shorts" | "embed" | "live" | "v") {
        return valid_video_id(segments[1]);
    }
    None
}

fn valid_video_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() == 11
        && trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        Some(trimmed.to_string())
    } else {
        None
    }
}

impl SiteExtractor for YoutubeExtractor {
    fn name(&self) -> &'static str {
        "youtube"
    }

    fn can_handle(&self, url: &str) -> bool {
        is_youtube_url(url) && extract_youtube_video_id(url).is_some()
    }

    fn extract<'a>(&'a self, url: &'a str, ctx: &'a ExtractContext) -> ExtractFuture<'a> {
        Box::pin(async move {
            let video_id = extract_youtube_video_id(url)
                .ok_or_else(|| CoreError::InvalidUrl("无法提取 YouTube 视频 ID".to_string()))?;
            let client = build_http_client(&ctx.proxy, YT_ANDROID_UA)?;
            let cookies = match ctx.resolve_cookies(url).await {
                Some(c) if !c.trim().is_empty() => Some(c),
                _ => ctx.resolve_cookies("https://www.youtube.com/").await,
            };

            let payload = json!({
                "videoId": video_id,
                "context": {
                    "client": {
                        "clientName": "ANDROID",
                        "clientVersion": "19.44.38",
                        "androidSdkVersion": 34,
                        "hl": "en",
                        "gl": "US"
                    }
                },
                "contentCheckOk": true,
                "racyCheckOk": true
            });

            let mut req = client
                .post(YT_INNERTUBE_URL)
                .header("Content-Type", "application/json")
                .header("X-YouTube-Client-Name", "3")
                .header("X-YouTube-Client-Version", "19.44.38")
                .json(&payload);
            if let Some(cookie) = cookies.as_deref() {
                req = req.header("Cookie", cookie);
            }

            let resp = req
                .send()
                .await
                .map_err(|e| CoreError::Network(format!("YouTube InnerTube request failed: {e}")))?;
            if !resp.status().is_success() {
                return Err(CoreError::Network(format!(
                    "YouTube returned HTTP {}",
                    resp.status()
                )));
            }
            let json_body: Value = resp
                .json()
                .await
                .map_err(|e| CoreError::Parse(format!("Invalid YouTube InnerTube JSON: {e}")))?;

            parse_innertube_player_response(&json_body, &video_id, url)
        })
    }
}

pub fn parse_innertube_player_response(
    json: &Value,
    fallback_id: &str,
    webpage_url: &str,
) -> Result<MediaCollection, CoreError> {
    if let Some(status) = json.pointer("/playabilityStatus/status").and_then(Value::as_str) {
        if status == "LOGIN_REQUIRED" {
            let reason = json
                .pointer("/playabilityStatus/reason")
                .and_then(Value::as_str)
                .unwrap_or("YouTube requires login to access this video");
            return Err(CoreError::AuthRequired(reason.to_string()));
        }
        if status == "ERROR" || status == "UNPLAYABLE" {
            let reason = json
                .pointer("/playabilityStatus/reason")
                .and_then(Value::as_str)
                .unwrap_or("Video is unavailable");
            return Err(CoreError::Parse(reason.to_string()));
        }
    }

    let details = json.get("videoDetails").unwrap_or(&Value::Null);
    let id = details
        .get("videoId")
        .and_then(Value::as_str)
        .unwrap_or(fallback_id)
        .to_string();
    let title = details
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("YouTube Video")
        .to_string();
    let author = details
        .get("author")
        .and_then(Value::as_str)
        .map(str::to_string);
    let author_url = details
        .get("channelId")
        .and_then(Value::as_str)
        .map(|cid| format!("https://www.youtube.com/channel/{cid}"));
    let description = details
        .get("shortDescription")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let duration = details
        .get("lengthSeconds")
        .and_then(Value::as_str)
        .and_then(|s| s.parse::<f64>().ok());
    let thumbnail = details
        .pointer("/thumbnail/thumbnails")
        .and_then(Value::as_array)
        .and_then(|arr| arr.last())
        .and_then(|t| t.get("url"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let published_at = json
        .pointer("/microformat/playerMicroformatRenderer/publishDate")
        .and_then(Value::as_str)
        .map(str::to_string);

    let mut subtitles = Vec::new();
    if let Some(tracks) = json
        .pointer("/captions/playerCaptionsTracklistRenderer/captionTracks")
        .and_then(Value::as_array)
    {
        for track in tracks {
            let Some(base_url) = track.get("baseUrl").and_then(Value::as_str) else {
                continue;
            };
            let lang = track
                .get("languageCode")
                .and_then(Value::as_str)
                .unwrap_or("und")
                .to_string();
            let label = track
                .pointer("/name/simpleText")
                .or_else(|| track.pointer("/name/runs/0/text"))
                .and_then(Value::as_str)
                .map(str::to_string);
            subtitles.push(SubtitleTrack {
                lang,
                label,
                url: format!("{base_url}&fmt=vtt"),
                ext: "vtt".to_string(),
            });
        }
    }

    let streaming = json
        .get("streamingData")
        .ok_or_else(|| CoreError::Parse("YouTube response missing streamingData".to_string()))?;

    let mut audio_streams = Vec::new();
    let mut video_streams = Vec::new();

    if let Some(adaptive) = streaming.get("adaptiveFormats").and_then(Value::as_array) {
        for fmt in adaptive {
            let Some(url) = fmt.get("url").and_then(Value::as_str) else {
                continue;
            };
            let mime = fmt.get("mimeType").and_then(Value::as_str).unwrap_or("");
            let itag = fmt.get("itag").and_then(Value::as_u64).unwrap_or(0);
            let bitrate = fmt.get("bitrate").and_then(Value::as_f64).map(|b| b / 1000.0);
            let filesize = fmt
                .get("contentLength")
                .and_then(Value::as_str)
                .and_then(|s| s.parse::<u64>().ok());

            if mime.starts_with("audio/") {
                let ext = if mime.contains("mp4") { "m4a" } else { "webm" };
                let acodec = parse_codecs(mime);
                audio_streams.push(MediaStream {
                    id: format!("yt-audio-{itag}"),
                    url: url.to_string(),
                    audio_url: None,
                    ext: ext.to_string(),
                    width: None,
                    height: None,
                    fps: None,
                    filesize,
                    duration,
                    bitrate,
                    label: Some(format!("Audio {ext} ({} kbps)", bitrate.unwrap_or(0.0).round() as u64)),
                    vcodec: None,
                    acodec,
                    is_hls: false,
                    http_headers: HashMap::new(),
                });
            }
        }
        audio_streams.sort_by(|a, b| {
            let m4a_a = (a.ext == "m4a") as u8;
            let m4a_b = (b.ext == "m4a") as u8;
            m4a_b.cmp(&m4a_a).then_with(|| {
                b.bitrate
                    .unwrap_or(0.0)
                    .partial_cmp(&a.bitrate.unwrap_or(0.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        });

        let best_audio_url = audio_streams.first().map(|a| a.url.clone());

        for fmt in adaptive {
            let Some(url) = fmt.get("url").and_then(Value::as_str) else {
                continue;
            };
            let mime = fmt.get("mimeType").and_then(Value::as_str).unwrap_or("");
            if !mime.starts_with("video/") {
                continue;
            }
            let itag = fmt.get("itag").and_then(Value::as_u64).unwrap_or(0);
            let width = fmt.get("width").and_then(Value::as_u64).map(|v| v as u32);
            let height = fmt.get("height").and_then(Value::as_u64).map(|v| v as u32);
            let fps = fmt.get("fps").and_then(Value::as_f64);
            let bitrate = fmt.get("bitrate").and_then(Value::as_f64).map(|b| b / 1000.0);
            let filesize = fmt
                .get("contentLength")
                .and_then(Value::as_str)
                .and_then(|s| s.parse::<u64>().ok());
            let ext = if mime.contains("mp4") { "mp4" } else { "webm" };
            let vcodec = parse_codecs(mime);
            let quality_label = fmt
                .get("qualityLabel")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| height.map(|h| format!("{h}p")));

            video_streams.push(MediaStream {
                id: format!("yt-{itag}"),
                url: url.to_string(),
                audio_url: best_audio_url.clone(),
                ext: ext.to_string(),
                width,
                height,
                fps,
                filesize,
                duration,
                bitrate,
                label: quality_label,
                vcodec,
                acodec: best_audio_url.as_ref().map(|_| "aac".to_string()),
                is_hls: false,
                http_headers: HashMap::new(),
            });
        }
    }

    if let Some(muxed) = streaming.get("formats").and_then(Value::as_array) {
        for fmt in muxed {
            let Some(url) = fmt.get("url").and_then(Value::as_str) else {
                continue;
            };
            let mime = fmt.get("mimeType").and_then(Value::as_str).unwrap_or("");
            let itag = fmt.get("itag").and_then(Value::as_u64).unwrap_or(0);
            let width = fmt.get("width").and_then(Value::as_u64).map(|v| v as u32);
            let height = fmt.get("height").and_then(Value::as_u64).map(|v| v as u32);
            let quality_label = fmt
                .get("qualityLabel")
                .and_then(Value::as_str)
                .map(|q| format!("{q} (直链)"))
                .or_else(|| height.map(|h| format!("{h}p (直链)")));
            video_streams.push(MediaStream {
                id: format!("yt-muxed-{itag}"),
                url: url.to_string(),
                audio_url: None,
                ext: if mime.contains("mp4") { "mp4" } else { "webm" }.to_string(),
                width,
                height,
                fps: fmt.get("fps").and_then(Value::as_f64),
                filesize: fmt
                    .get("contentLength")
                    .and_then(Value::as_str)
                    .and_then(|s| s.parse::<u64>().ok()),
                duration,
                bitrate: fmt.get("bitrate").and_then(Value::as_f64).map(|b| b / 1000.0),
                label: quality_label,
                vcodec: parse_codecs(mime),
                acodec: Some("aac".to_string()),
                is_hls: false,
                http_headers: HashMap::new(),
            });
        }
    }

    if let Some(hls_url) = streaming.get("hlsManifestUrl").and_then(Value::as_str) {
        video_streams.push(MediaStream {
            id: "yt-hls".to_string(),
            url: hls_url.to_string(),
            audio_url: None,
            ext: "mp4".to_string(),
            width: None,
            height: None,
            fps: None,
            filesize: None,
            duration,
            bitrate: None,
            label: Some("HLS Stream".to_string()),
            vcodec: None,
            acodec: None,
            is_hls: true,
            http_headers: HashMap::new(),
        });
    }

    video_streams.sort_by(|a, b| {
        let mp4_a = (a.ext == "mp4") as u8;
        let mp4_b = (b.ext == "mp4") as u8;
        b.height
            .unwrap_or(0)
            .cmp(&a.height.unwrap_or(0))
            .then_with(|| mp4_b.cmp(&mp4_a))
    });

    if video_streams.is_empty() && audio_streams.is_empty() {
        return Err(CoreError::Parse(
            "YouTube 响应中未找到可直接下载的媒体流".to_string(),
        ));
    }

    let mut items = Vec::new();
    if !video_streams.is_empty() {
        items.push(MediaItem {
            index: 1,
            kind: MediaKind::Video,
            thumbnail: thumbnail.clone(),
            live_photo_video_url: None,
            streams: video_streams,
        });
    }
    if !audio_streams.is_empty() {
        items.push(MediaItem {
            index: (items.len() + 1) as u32,
            kind: MediaKind::Audio,
            thumbnail: thumbnail.clone(),
            live_photo_video_url: None,
            streams: audio_streams,
        });
    }

    Ok(MediaCollection {
        id,
        platform: "youtube".to_string(),
        title,
        author,
        webpage_url: webpage_url.to_string(),
        thumbnail,
        current_index: Some(1),
        items,
        description,
        published_at,
        author_url,
        subtitles,
    })
}

fn parse_codecs(mime: &str) -> Option<String> {
    let idx = mime.find("codecs=\"")?;
    let rest = &mime[idx + 8..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extracts_video_ids_from_all_youtube_url_forms() {
        assert_eq!(
            extract_youtube_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_youtube_video_id("https://youtu.be/dQw4w9WgXcQ?si=abc").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_youtube_video_id("https://www.youtube.com/shorts/dQw4w9WgXcQ").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_youtube_video_id("https://music.youtube.com/watch?v=dQw4w9WgXcQ").as_deref(),
            Some("dQw4w9WgXcQ")
        );
    }

    #[test]
    fn parses_innertube_adaptive_muxed_audio_and_subtitles() {
        let payload = json!({
            "playabilityStatus": { "status": "OK" },
            "videoDetails": {
                "videoId": "dQw4w9WgXcQ",
                "title": "Sample YouTube Video",
                "author": "Demo Channel",
                "channelId": "UC123456",
                "shortDescription": "Full video description",
                "lengthSeconds": "212",
                "thumbnail": {
                    "thumbnails": [{ "url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/maxresdefault.jpg" }]
                }
            },
            "microformat": {
                "playerMicroformatRenderer": { "publishDate": "2025-01-15" }
            },
            "captions": {
                "playerCaptionsTracklistRenderer": {
                    "captionTracks": [{
                        "baseUrl": "https://www.youtube.com/api/timedtext?v=dQw4w9WgXcQ&lang=en",
                        "languageCode": "en",
                        "name": { "simpleText": "English" }
                    }]
                }
            },
            "streamingData": {
                "formats": [{
                    "itag": 18,
                    "url": "https://rr1.googlevideo.com/videoplayback?itag=18",
                    "mimeType": "video/mp4; codecs=\"avc1.42001E, mp4a.40.2\"",
                    "width": 640,
                    "height": 360,
                    "qualityLabel": "360p"
                }],
                "adaptiveFormats": [
                    {
                        "itag": 137,
                        "url": "https://rr1.googlevideo.com/videoplayback?itag=137",
                        "mimeType": "video/mp4; codecs=\"avc1.640028\"",
                        "width": 1920,
                        "height": 1080,
                        "fps": 60,
                        "bitrate": 4000000,
                        "qualityLabel": "1080p60"
                    },
                    {
                        "itag": 140,
                        "url": "https://rr1.googlevideo.com/videoplayback?itag=140",
                        "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                        "bitrate": 129000
                    }
                ]
            }
        });

        let col = parse_innertube_player_response(
            &payload,
            "dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        )
        .unwrap();

        assert_eq!(col.platform, "youtube");
        assert_eq!(col.published_at.as_deref(), Some("2025-01-15"));
        assert_eq!(col.subtitles.len(), 1);
        assert_eq!(col.subtitles[0].lang, "en");
        assert_eq!(col.items.len(), 2);
        assert_eq!(col.items[0].kind, MediaKind::Video);
        assert_eq!(col.items[0].streams[0].height, Some(1080));
        assert_eq!(
            col.items[0].streams[0].audio_url.as_deref(),
            Some("https://rr1.googlevideo.com/videoplayback?itag=140")
        );
        assert_eq!(col.items[1].kind, MediaKind::Audio);
    }
}
