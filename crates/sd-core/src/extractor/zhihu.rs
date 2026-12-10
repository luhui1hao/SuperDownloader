use crate::error::CoreError;
use crate::extractor::{ExtractContext, ExtractFuture, SiteExtractor};
use crate::model::{MediaCollection, MediaItem, MediaKind, MediaStream};
use crate::transfer::build_http_client;
use reqwest::Client;
use serde::Deserialize;
use std::cmp::Ordering;
use std::collections::HashMap;

const ZHIHU_API_BASE: &str = "https://api.zhihu.com";
const ZHIHU_LENS_BASE: &str = "https://lens.zhihu.com";
const ZHIHU_USER_AGENT: &str = "ZhihuHybrid Default";

#[derive(Debug, Clone, Deserialize)]
pub struct ZhihuAnswer {
    pub answer_id: String,
    pub video_id: String,
    pub title: String,
    pub uploader: Option<String>,
    pub thumbnail: Option<String>,
    pub formats: Vec<ZhihuFormat>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ZhihuFormat {
    pub quality: String,
    pub url: String,
    pub ext: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub filesize: Option<u64>,
    pub duration: Option<f64>,
    pub bitrate: Option<f64>,
}

impl ZhihuAnswer {
    pub fn select_format(&self, requested: &str) -> Option<&ZhihuFormat> {
        if let Some(quality) = requested.strip_prefix("zhihu-") {
            if let Some(format) = self
                .formats
                .iter()
                .find(|format| format.quality.eq_ignore_ascii_case(quality))
            {
                return Some(format);
            }
        }

        let compare = |left: &&ZhihuFormat, right: &&ZhihuFormat| {
            format_score(left)
                .partial_cmp(&format_score(right))
                .unwrap_or(Ordering::Equal)
        };
        if requested == "worst" {
            self.formats.iter().min_by(compare)
        } else {
            self.formats.iter().max_by(compare)
        }
    }

    pub fn into_media_collection(self, webpage_url: &str) -> MediaCollection {
        let streams = self
            .formats
            .into_iter()
            .map(|format| MediaStream {
                id: format!("zhihu-{}", format.quality),
                url: format.url,
                audio_url: None,
                ext: format.ext,
                width: format.width,
                height: format.height,
                fps: format.fps,
                filesize: format.filesize,
                duration: format.duration,
                bitrate: format.bitrate,
                label: Some(format.quality),
                vcodec: Some("h264".to_string()),
                acodec: Some("aac".to_string()),
                is_hls: false,
                http_headers: HashMap::new(),
            })
            .collect();

        MediaCollection {
            id: self.video_id,
            platform: "zhihu".to_string(),
            title: self.title,
            author: self.uploader,
            webpage_url: webpage_url.to_string(),
            thumbnail: self.thumbnail.clone(),
            current_index: None,
            items: vec![MediaItem {
                index: 1,
                kind: MediaKind::Video,
                thumbnail: self.thumbnail,
                live_photo_video_url: None,
                streams,
            }],
            ..Default::default()
        }
    }
}

pub struct ZhihuExtractor;

impl SiteExtractor for ZhihuExtractor {
    fn name(&self) -> &'static str {
        "zhihu"
    }

    fn can_handle(&self, url: &str) -> bool {
        is_answer_url(url)
    }

    fn extract<'a>(&'a self, url: &'a str, ctx: &'a ExtractContext) -> ExtractFuture<'a> {
        Box::pin(async move {
            let answer = resolve_answer(url, &ctx.proxy)
                .await
                .map_err(CoreError::Parse)?;
            Ok(answer.into_media_collection(url))
        })
    }
}

#[derive(Deserialize)]
struct ApiAnswerResponse {
    content: Option<String>,
    question: Option<ApiQuestion>,
    author: Option<ApiAuthor>,
}

#[derive(Deserialize)]
struct ApiQuestion {
    title: Option<String>,
}

#[derive(Deserialize)]
struct ApiAuthor {
    name: Option<String>,
}

#[derive(Deserialize)]
struct LensVideoResponse {
    title: Option<String>,
    cover_url: Option<String>,
    playlist: Option<HashMap<String, LensPlaylistItem>>,
}

#[derive(Deserialize)]
struct LensPlaylistItem {
    play_url: Option<String>,
    format: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    fps: Option<f64>,
    size: Option<u64>,
    duration: Option<f64>,
    bitrate: Option<f64>,
}

fn quality_rank(quality: &str) -> u8 {
    match quality {
        "LD" => 0,
        "SD" => 1,
        "HD" => 2,
        "FULL_HD" => 3,
        "UHD" => 4,
        _ => 0,
    }
}

fn format_score(format: &ZhihuFormat) -> f64 {
    let pixels = format.width.unwrap_or_default() as f64 * format.height.unwrap_or_default() as f64;
    pixels * 1_000_000.0 + format.bitrate.unwrap_or_default()
}

pub fn answer_id(value: &str) -> Option<String> {
    let parsed = url::Url::parse(value).ok()?;
    let host = parsed.host_str()?;
    if host != "zhihu.com" && !host.ends_with(".zhihu.com") {
        return None;
    }

    let segments = parsed.path_segments()?.collect::<Vec<_>>();
    match segments.as_slice() {
        ["question", question_id, "answer", answer_id]
            if is_ascii_id(question_id) && is_ascii_id(answer_id) =>
        {
            Some((*answer_id).to_string())
        }
        _ => None,
    }
}

pub fn is_answer_url(value: &str) -> bool {
    answer_id(value).is_some()
}

pub async fn resolve_answer(value: &str, proxy: &str) -> Result<ZhihuAnswer, String> {
    resolve_answer_with_bases(value, proxy, ZHIHU_API_BASE, ZHIHU_LENS_BASE).await
}

async fn resolve_answer_with_bases(
    value: &str,
    proxy: &str,
    api_base: &str,
    lens_base: &str,
) -> Result<ZhihuAnswer, String> {
    let answer_id = answer_id(value).ok_or_else(|| "Invalid Zhihu answer URL".to_string())?;
    let client = build_http_client(proxy, ZHIHU_USER_AGENT)
        .map_err(|error| format!("Failed to initialize Zhihu HTTP client: {error}"))?;

    let answer_url = format!(
        "{}/answers/{}?include=content%2Cexcerpt%2Cquestion%2Cauthor",
        api_base.trim_end_matches('/'),
        answer_id
    );
    let answer: ApiAnswerResponse = fetch_json(&client, &answer_url).await?;

    let content = answer.content.as_deref().unwrap_or("");
    let video_id = extract_video_id_from_content(content)
        .ok_or_else(|| "No video was found in this Zhihu answer".to_string())?;

    let video_url = format!("{}/api/v4/videos/{}", lens_base.trim_end_matches('/'), video_id);
    let video: LensVideoResponse = fetch_json(&client, &video_url).await?;

    let mut by_url: HashMap<String, ZhihuFormat> = HashMap::new();
    for (quality, item) in video.playlist.unwrap_or_default() {
        let Some(play_url) = item.play_url.filter(|url| !url.is_empty()) else {
            continue;
        };
        let should_replace = by_url
            .get(&play_url)
            .is_none_or(|current| quality_rank(&quality) > quality_rank(&current.quality));
        if should_replace {
            by_url.insert(
                play_url.clone(),
                ZhihuFormat {
                    quality,
                    url: play_url,
                    ext: item.format.unwrap_or_else(|| "mp4".to_string()),
                    width: item.width,
                    height: item.height,
                    fps: item.fps,
                    filesize: item.size,
                    duration: item.duration,
                    bitrate: item.bitrate,
                },
            );
        }
    }

    let mut formats: Vec<ZhihuFormat> = by_url.into_values().collect();
    if formats.is_empty() {
        return Err("Zhihu returned no playable video formats".to_string());
    }
    formats.sort_by(|left, right| {
        format_score(right)
            .partial_cmp(&format_score(left))
            .unwrap_or(Ordering::Equal)
    });

    let title = answer
        .question
        .and_then(|question| question.title)
        .filter(|title| !title.trim().is_empty())
        .or_else(|| video.title.filter(|title| !title.trim().is_empty()))
        .unwrap_or_else(|| format!("Zhihu answer {answer_id}"));

    Ok(ZhihuAnswer {
        answer_id,
        video_id,
        title,
        uploader: answer.author.and_then(|author| author.name),
        thumbnail: video.cover_url,
        formats,
    })
}

async fn fetch_json<T: for<'de> Deserialize<'de>>(client: &Client, url: &str) -> Result<T, String> {
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|error| format!("Unable to reach Zhihu API: {error}"))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        let detail: String = body.chars().take(240).collect();
        return Err(format!(
            "Unable to parse Zhihu answer: Zhihu API returned {status}: {detail}"
        ));
    }
    response
        .json::<T>()
        .await
        .map_err(|error| format!("Invalid response from Zhihu API: {error}"))
}

fn extract_video_id_from_content(content: &str) -> Option<String> {
    extract_data_lens_id(content).or_else(|| extract_zhihu_video_url_id(content))
}

fn extract_data_lens_id(content: &str) -> Option<String> {
    let lower = content.to_ascii_lowercase();
    let needle = "data-lens-id=";
    let mut offset = 0;
    while let Some(pos) = lower[offset..].find(needle) {
        let after = &content[offset + pos + needle.len()..];
        let mut chars = after.chars();
        if let Some(quote @ ('"' | '\'')) = chars.next() {
            let digits: String = chars.take_while(|c| c.is_ascii_digit()).collect();
            let rest = &after[1 + digits.len()..];
            if !digits.is_empty() && rest.starts_with(quote) {
                return Some(digits);
            }
        }
        offset += pos + needle.len();
    }
    None
}

fn extract_zhihu_video_url_id(content: &str) -> Option<String> {
    let lower = content.to_ascii_lowercase();
    for marker in ["zhihu.com/zvideo/", "zhihu.com/video/"] {
        let mut offset = 0;
        while let Some(pos) = lower[offset..].find(marker) {
            let after = &content[offset + pos + marker.len()..];
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                return Some(digits);
            }
            offset += pos + marker.len();
        }
    }
    None
}

fn is_ascii_id(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    const REPORTED_URL: &str =
        "https://www.zhihu.com/question/641916009/answer/2062868869061021729";

    fn answer_fixture() -> ZhihuAnswer {
        serde_json::from_str(
            r#"{
                "answer_id":"2062868869061021729",
                "video_id":"2062868830582485823",
                "title":"AI question",
                "uploader":"ZLKCJNB",
                "thumbnail":"https://pic.zhimg.com/cover.jpg",
                "formats":[
                    {"quality":"SD","url":"https://video.example/sd.mp4","ext":"mp4","width":478,"height":848,"fps":30,"filesize":1484517,"duration":28.398,"bitrate":418},
                    {"quality":"HD","url":"https://video.example/hd.mp4","ext":"mp4","width":720,"height":1280,"fps":30,"filesize":2620742,"duration":28.398,"bitrate":738}
                ]
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn recognizes_reported_zhihu_answer_url() {
        assert_eq!(
            answer_id(REPORTED_URL).as_deref(),
            Some("2062868869061021729")
        );
    }

    #[test]
    fn rejects_lookalike_hosts_and_non_answer_pages() {
        assert!(!is_answer_url(
            "https://www.zhihu.com.example/question/641916009/answer/2062868869061021729"
        ));
        assert!(!is_answer_url("https://www.zhihu.com/question/641916009"));
    }

    #[test]
    fn extracts_video_id_from_lens_attr_and_video_links() {
        assert_eq!(
            extract_video_id_from_content(r#"<a class="video-box" data-lens-id="123456789"></a>"#)
                .as_deref(),
            Some("123456789")
        );
        assert_eq!(
            extract_video_id_from_content(r#"<div DATA-LENS-ID='987654'></div>"#).as_deref(),
            Some("987654")
        );
        assert_eq!(
            extract_video_id_from_content(r#"Watch https://www.zhihu.com/zvideo/555666 now"#)
                .as_deref(),
            Some("555666")
        );
        assert_eq!(
            extract_video_id_from_content(r#"Watch https://www.zhihu.com/video/777888 now"#)
                .as_deref(),
            Some("777888")
        );
        assert_eq!(extract_video_id_from_content("<p>No video here</p>"), None);
    }

    #[test]
    fn selects_requested_best_and_worst_formats() {
        let answer = answer_fixture();

        assert_eq!(answer.select_format("zhihu-SD").unwrap().quality, "SD");
        assert_eq!(answer.select_format("best").unwrap().quality, "HD");
        assert_eq!(answer.select_format("worst").unwrap().quality, "SD");
    }

    #[tokio::test]
    async fn resolves_answer_pure_rust_against_mock_http_server() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());

        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (socket, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    let mut reader = BufReader::new(socket);
                    let mut request_line = String::new();
                    reader.read_line(&mut request_line).await.unwrap();
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).await.unwrap_or(0) == 0 || line == "\r\n" {
                            break;
                        }
                    }

                    let body = if request_line.contains("/answers/2062868869061021729") {
                        r#"{
                            "content": "<a data-lens-id=\"2062868830582485823\"></a>",
                            "question": { "title": "AI question" },
                            "author": { "name": "ZLKCJNB" }
                        }"#
                    } else if request_line.contains("/api/v4/videos/2062868830582485823") {
                        r#"{
                            "title": "Fallback title",
                            "cover_url": "https://pic.zhimg.com/cover.jpg",
                            "playlist": {
                                "SD": { "play_url": "https://video.example/sd.mp4", "format": "mp4", "width": 478, "height": 848, "fps": 30, "size": 1484517, "duration": 28.398, "bitrate": 418 },
                                "LD": { "play_url": "https://video.example/sd.mp4", "format": "mp4", "width": 478, "height": 848 },
                                "HD": { "play_url": "https://video.example/hd.mp4", "format": "mp4", "width": 720, "height": 1280, "fps": 30, "size": 2620742, "duration": 28.398, "bitrate": 738 }
                            }
                        }"#
                    } else {
                        "{}"
                    };

                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let mut socket = reader.into_inner();
                    socket.write_all(response.as_bytes()).await.unwrap();
                });
            }
        });

        let answer = resolve_answer_with_bases(REPORTED_URL, "", &base, &base)
            .await
            .unwrap();
        server.await.unwrap();

        assert_eq!(answer.answer_id, "2062868869061021729");
        assert_eq!(answer.video_id, "2062868830582485823");
        assert_eq!(answer.title, "AI question");
        assert_eq!(answer.uploader.as_deref(), Some("ZLKCJNB"));
        assert_eq!(answer.formats.len(), 2);
        assert_eq!(answer.select_format("best").unwrap().quality, "HD");
        assert_eq!(answer.select_format("worst").unwrap().quality, "SD");
    }

    #[tokio::test]
    #[ignore = "requires live Zhihu network access"]
    async fn resolves_reported_answer_live() {
        let answer = resolve_answer(REPORTED_URL, "").await.unwrap();

        assert_eq!(answer.video_id, "2062868830582485823");
        assert!(!answer.formats.is_empty());
    }
}
