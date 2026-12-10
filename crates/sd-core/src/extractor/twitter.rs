use crate::cookie::{extract_cookie_value, has_cookie};
use crate::error::CoreError;
use crate::extractor::{ExtractContext, ExtractFuture, SiteExtractor};
use crate::model::{MediaCollection, MediaItem, MediaKind, MediaStream};
use crate::transfer::build_http_client;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use url::Url;

const TWITTER_BEARER_TOKEN: &str = "AAAAAAAAAAAAAAAAAAAAANRILgAAAAAAnNwIzUejRCOuH5E6I8xnZz4puTs%3D1Zv7ttfk8LF81IUq16cHjhLTvJu4FA33AGWWjCpTnA";
const TWITTER_GRAPHQL_TWEET_URL: &str =
    "https://x.com/i/api/graphql/xOhkmRac04YFZmOzU9PJHg/TweetResultByRestId";
const TWITTER_SYNDICATION_BASE: &str = "https://cdn.syndication.twimg.com/tweet-result";
const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";

const IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "avif"];

pub struct TwitterExtractor;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTweetUrl {
    pub tweet_id: String,
    pub selected_index: Option<u32>,
}

pub fn parse_tweet_url(raw: &str) -> Option<ParsedTweetUrl> {
    let parsed = Url::parse(raw).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    let is_x_host = matches!(
        host.as_str(),
        "x.com"
            | "www.x.com"
            | "mobile.x.com"
            | "twitter.com"
            | "www.twitter.com"
            | "mobile.twitter.com"
            | "fxtwitter.com"
            | "vxtwitter.com"
            | "fixupx.com"
    );
    if !is_x_host {
        return None;
    }

    let segments: Vec<&str> = parsed
        .path_segments()?
        .filter(|segment| !segment.is_empty())
        .collect();

    let status_pos = segments
        .iter()
        .position(|segment| *segment == "status" || *segment == "statuses")?;
    let tweet_id = *segments.get(status_pos + 1)?;
    if tweet_id.is_empty() || !tweet_id.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    let selected_index = match (segments.get(status_pos + 2), segments.get(status_pos + 3)) {
        (Some(&"photo" | &"video"), Some(index)) => index.parse::<u32>().ok().filter(|&n| n > 0),
        _ => None,
    };

    Some(ParsedTweetUrl {
        tweet_id: tweet_id.to_string(),
        selected_index,
    })
}

/// Computes the deterministic token required by Twitter's public syndication endpoint.
pub fn syndication_token(tweet_id: &str) -> String {
    let id_num: f64 = tweet_id.parse().unwrap_or(0.0);
    let value = (id_num / 1e15) * std::f64::consts::PI;
    to_base36_fractional(value)
        .chars()
        .filter(|&c| c != '0' && c != '.')
        .collect()
}

fn to_base36_fractional(value: f64) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if !value.is_finite() || value <= 0.0 {
        return "0".to_string();
    }
    let mut int_part = value.trunc() as u64;
    let mut frac = value.fract();
    let mut out = String::new();

    if int_part == 0 {
        out.push('0');
    } else {
        let mut digits = Vec::new();
        while int_part > 0 {
            digits.push(DIGITS[(int_part % 36) as usize] as char);
            int_part /= 36;
        }
        digits.reverse();
        out.extend(digits);
    }

    if frac > 0.0 {
        out.push('.');
        for _ in 0..12 {
            frac *= 36.0;
            let digit = frac.trunc() as usize;
            out.push(DIGITS[digit.min(35)] as char);
            frac = frac.fract();
            if frac < 1e-12 {
                break;
            }
        }
    }
    out
}

impl SiteExtractor for TwitterExtractor {
    fn name(&self) -> &'static str {
        "twitter"
    }

    fn can_handle(&self, url: &str) -> bool {
        parse_tweet_url(url).is_some()
    }

    fn extract<'a>(&'a self, url: &'a str, ctx: &'a ExtractContext) -> ExtractFuture<'a> {
        Box::pin(async move {
            let parsed = parse_tweet_url(url)
                .ok_or_else(|| CoreError::InvalidUrl("Invalid X/Twitter status URL".to_string()))?;
            let mut cookies = ctx.resolve_cookies(url).await;
            if !has_cookie(cookies.as_deref(), "auth_token") {
                for fallback_origin in ["https://x.com/", "https://twitter.com/"] {
                    if let Some(candidate) = ctx.resolve_cookies(fallback_origin).await {
                        if has_cookie(Some(&candidate), "auth_token") {
                            cookies = Some(candidate);
                            break;
                        }
                        if cookies.is_none() {
                            cookies = Some(candidate);
                        }
                    }
                }
            }
            let logged_in = has_cookie(cookies.as_deref(), "auth_token");
            let client = build_http_client(&ctx.proxy, BROWSER_USER_AGENT)?;

            // 1. If authenticated cookies are available, try GraphQL first (supports age-gated/protected tweets).
            if logged_in {
                if let Some(cookie_header) = cookies.as_deref() {
                    match fetch_graphql_tweet(&client, &parsed.tweet_id, cookie_header).await {
                        Ok(json) => {
                            return parse_graphql_tweet_response(&json, url, &parsed, true);
                        }
                        Err(CoreError::AuthRequired(message)) => {
                            return Err(CoreError::AuthRequired(message));
                        }
                        Err(_) => {
                            // Fall through to syndication or WebView fallback.
                        }
                    }
                }
            }

            // 2. Fast public Syndication API (no login needed for public tweets).
            if let Ok(json) =
                fetch_syndication_tweet(&client, TWITTER_SYNDICATION_BASE, &parsed.tweet_id).await
            {
                if let Ok(collection) = parse_syndication_tweet(&json, url, &parsed) {
                    return Ok(collection);
                }
            }

            // 3. WebView fallback for anti-bot / rotated GraphQL queries / authenticated mobile WebView.
            let script = r#"(function(){
                const imgs = Array.from(document.querySelectorAll('article img[src*="pbs.twimg.com/media/"]')).map(i => i.src);
                const vids = Array.from(document.querySelectorAll('article video, article video source')).map(v => v.src).filter(Boolean);
                const title = document.title || "";
                return JSON.stringify({ title, imgs, vids });
            })()"#;
            if let Ok(raw) = ctx
                .bridge
                .fetch_via_webview(url.to_string(), script.to_string())
                .await
            {
                if let Ok(collection) = parse_webview_fallback(&raw, url, &parsed) {
                    return Ok(collection);
                }
            }

            if !logged_in {
                return Err(CoreError::AuthRequired(
                    "无法读取该 X 帖子，可能需要登录 X 账号后重试".to_string(),
                ));
            }
            Err(CoreError::Parse(
                "No downloadable video or image media was found in this X post".to_string(),
            ))
        })
    }
}

async fn fetch_syndication_tweet(
    client: &reqwest::Client,
    base_url: &str,
    tweet_id: &str,
) -> Result<Value, CoreError> {
    let token = syndication_token(tweet_id);
    let url = format!("{base_url}?id={tweet_id}&lang=en&token={token}");
    let response = client
        .get(&url)
        .header("Referer", "https://platform.twitter.com/")
        .send()
        .await
        .map_err(|error| CoreError::Network(format!("Twitter syndication request failed: {error}")))?;

    if !response.status().is_success() {
        return Err(CoreError::Network(format!(
            "Twitter syndication returned HTTP {}",
            response.status()
        )));
    }
    response
        .json::<Value>()
        .await
        .map_err(|error| CoreError::Parse(format!("Invalid Twitter syndication JSON: {error}")))
}

async fn fetch_graphql_tweet(
    client: &reqwest::Client,
    tweet_id: &str,
    cookie_header: &str,
) -> Result<Value, CoreError> {
    let ct0 = extract_cookie_value(cookie_header, "ct0").ok_or_else(|| {
        CoreError::AuthRequired("X 登录态缺少 ct0 CSRF Cookie，请重新登录 X".to_string())
    })?;
    let variables = serde_json::json!({
        "tweetId": tweet_id,
        "withCommunity": false,
        "includePromotedContent": false,
        "withVoice": false,
    });
    let features = serde_json::json!({
        "creator_subscriptions_tweet_preview_api_enabled": true,
        "tweetypie_unmention_optimization_enabled": true,
        "responsive_web_edit_tweet_api_enabled": true,
        "graphql_is_translatable_rweb_tweet_is_translatable_enabled": true,
        "view_counts_everywhere_api_enabled": true,
        "longform_notetweets_consumption_enabled": true,
        "responsive_web_twitter_article_tweet_consumption_enabled": true,
        "tweet_awards_web_tipping_enabled": false,
        "freedom_of_speech_not_reach_fetch_enabled": true,
        "standardized_nudges_misinfo": true,
        "responsive_web_graphql_exclude_directive_enabled": true,
        "verified_phone_label_enabled": false,
        "responsive_web_media_download_video_enabled": true,
        "responsive_web_graphql_timeline_navigation_enabled": true,
        "responsive_web_enhance_cards_enabled": false,
    });

    let response = client
        .get(TWITTER_GRAPHQL_TWEET_URL)
        .query(&[
            ("variables", variables.to_string()),
            ("features", features.to_string()),
        ])
        .header("Authorization", format!("Bearer {TWITTER_BEARER_TOKEN}"))
        .header("Cookie", cookie_header)
        .header("x-csrf-token", ct0)
        .header("x-twitter-auth-type", "OAuth2Session")
        .header("x-twitter-active-user", "yes")
        .header("Referer", "https://x.com/")
        .send()
        .await
        .map_err(|error| CoreError::Network(format!("X GraphQL request failed: {error}")))?;

    if response.status() == reqwest::StatusCode::UNAUTHORIZED
        || response.status() == reqwest::StatusCode::FORBIDDEN
    {
        return Err(CoreError::AuthRequired(
            "X 登录态已失效，请在内置浏览器中重新登录 X".to_string(),
        ));
    }
    if !response.status().is_success() {
        return Err(CoreError::Network(format!(
            "X GraphQL returned HTTP {}",
            response.status()
        )));
    }
    response
        .json::<Value>()
        .await
        .map_err(|error| CoreError::Parse(format!("Invalid X GraphQL JSON: {error}")))
}

pub fn parse_graphql_tweet_response(
    json: &Value,
    webpage_url: &str,
    parsed: &ParsedTweetUrl,
    is_logged_in: bool,
) -> Result<MediaCollection, CoreError> {
    let raw_result = json
        .pointer("/data/tweetResult/result")
        .or_else(|| json.pointer("/tweetResult/result"))
        .ok_or_else(|| CoreError::Parse("Missing tweetResult in X response".to_string()))?;

    let result = if raw_result.get("__typename").and_then(Value::as_str)
        == Some("TweetWithVisibilityResults")
    {
        raw_result.get("tweet").unwrap_or(raw_result)
    } else {
        raw_result
    };

    if result.get("__typename").and_then(Value::as_str) == Some("TweetTombstone") {
        if let Some(reason) = result
            .pointer("/tombstone/text/text")
            .and_then(Value::as_str)
            .filter(|text| !text.trim().is_empty())
        {
            return Err(CoreError::Parse(reason.to_string()));
        }
        if !is_logged_in {
            return Err(CoreError::AuthRequired(
                "X returned an unavailable post response; retry with a browser login".to_string(),
            ));
        }
        return Err(CoreError::Parse(
            "This X post is unavailable to the signed-in account; check that it can be viewed in the browser".to_string(),
        ));
    }

    let legacy = result
        .get("legacy")
        .ok_or_else(|| CoreError::Parse("Missing legacy tweet object".to_string()))?;
    let user_legacy = result.pointer("/core/user_results/result/legacy");
    let author = user_legacy
        .and_then(|u| u.get("name"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let raw_text = legacy
        .get("full_text")
        .or_else(|| legacy.get("text"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let title = format_tweet_title(author.as_deref(), raw_text, &parsed.tweet_id);

    let mut media_list = collect_legacy_media(legacy);
    if media_list.is_empty() {
        if let Some(quoted_legacy) = result
            .pointer("/quoted_status_result/result/legacy")
            .or_else(|| result.pointer("/quoted_status_result/result/tweet/legacy"))
        {
            media_list = collect_legacy_media(quoted_legacy);
        }
    }

    build_collection_from_media(
        &parsed.tweet_id,
        title,
        author,
        webpage_url,
        parsed.selected_index,
        &media_list,
    )
}

pub fn parse_syndication_tweet(
    json: &Value,
    webpage_url: &str,
    parsed: &ParsedTweetUrl,
) -> Result<MediaCollection, CoreError> {
    if json.get("__typename").and_then(Value::as_str) == Some("TweetTombstone") {
        return Err(CoreError::AuthRequired(
            "X returned an unavailable post response; retry with a browser login".to_string(),
        ));
    }

    let author = json
        .pointer("/user/name")
        .and_then(Value::as_str)
        .map(str::to_string);
    let raw_text = json
        .get("text")
        .or_else(|| json.get("full_text"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let title = format_tweet_title(author.as_deref(), raw_text, &parsed.tweet_id);

    let mut media_list = collect_syndication_media(json);
    if media_list.is_empty() {
        if let Some(quoted) = json.get("quoted_tweet") {
            media_list = collect_syndication_media(quoted);
        }
    }

    build_collection_from_media(
        &parsed.tweet_id,
        title,
        author,
        webpage_url,
        parsed.selected_index,
        &media_list,
    )
}

fn parse_webview_fallback(
    raw_json: &str,
    webpage_url: &str,
    parsed: &ParsedTweetUrl,
) -> Result<MediaCollection, CoreError> {
    let value: Value = serde_json::from_str(raw_json)
        .map_err(|error| CoreError::Parse(format!("Invalid WebView fallback JSON: {error}")))?;
    let title = value
        .get("title")
        .and_then(Value::as_str)
        .filter(|t| !t.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("X post {}", parsed.tweet_id));

    let mut items = Vec::new();
    let mut seen = HashSet::new();

    if let Some(vids) = value.get("vids").and_then(Value::as_array) {
        for vid in vids.iter().filter_map(Value::as_str) {
            if !vid.starts_with("http") || !seen.insert(vid.to_string()) {
                continue;
            }
            let is_hls = vid.contains(".m3u8");
            items.push(MediaItem {
                index: (items.len() + 1) as u32,
                kind: MediaKind::Video,
                thumbnail: None,
                live_photo_video_url: None,
                streams: vec![MediaStream {
                    id: if is_hls { "hls".into() } else { "mp4".into() },
                    url: vid.to_string(),
                    audio_url: None,
                    ext: "mp4".to_string(),
                    width: None,
                    height: None,
                    fps: None,
                    filesize: None,
                    duration: None,
                    bitrate: None,
                    label: Some("video".to_string()),
                    vcodec: Some("h264".to_string()),
                    acodec: Some("aac".to_string()),
                    is_hls,
                    http_headers: HashMap::new(),
                }],
            });
        }
    }

    if let Some(imgs) = value.get("imgs").and_then(Value::as_array) {
        for img in imgs.iter().filter_map(Value::as_str) {
            let orig = to_orig_photo_url(img);
            if !seen.insert(orig.clone()) {
                continue;
            }
            items.push(MediaItem {
                index: (items.len() + 1) as u32,
                kind: MediaKind::Image,
                thumbnail: Some(orig.clone()),
                live_photo_video_url: None,
                streams: vec![MediaStream {
                    id: "image".to_string(),
                    url: orig,
                    audio_url: None,
                    ext: detect_photo_ext(img),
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
            });
        }
    }

    if items.is_empty() {
        return Err(CoreError::Parse("No media found via WebView".to_string()));
    }

    let thumbnail = items.first().and_then(|item| item.thumbnail.clone());
    Ok(MediaCollection {
        id: parsed.tweet_id.clone(),
        platform: "twitter".to_string(),
        title,
        author: None,
        webpage_url: webpage_url.to_string(),
        thumbnail,
        current_index: parsed.selected_index,
        items,
        ..Default::default()
    })
}

fn collect_legacy_media(legacy: &Value) -> Vec<&Value> {
    if let Some(media) = legacy
        .pointer("/extended_entities/media")
        .and_then(Value::as_array)
    {
        if !media.is_empty() {
            return media.iter().collect();
        }
    }
    legacy
        .pointer("/entities/media")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().collect())
        .unwrap_or_default()
}

fn collect_syndication_media(tweet: &Value) -> Vec<&Value> {
    if let Some(details) = tweet.get("mediaDetails").and_then(Value::as_array) {
        if !details.is_empty() {
            return details.iter().collect();
        }
    }
    collect_legacy_media(tweet)
}

fn build_collection_from_media(
    tweet_id: &str,
    title: String,
    author: Option<String>,
    webpage_url: &str,
    selected_index: Option<u32>,
    media_list: &[&Value],
) -> Result<MediaCollection, CoreError> {
    let mut items = Vec::new();
    let mut seen_urls = HashSet::new();

    for media in media_list {
        let media_type = media
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("photo");
        match media_type {
            "photo" => {
                let Some(raw_url) = media
                    .get("media_url_https")
                    .or_else(|| media.get("media_url"))
                    .and_then(Value::as_str)
                else {
                    continue;
                };
                let orig_url = to_orig_photo_url(raw_url);
                if !seen_urls.insert(orig_url.clone()) {
                    continue;
                }
                let width = media
                    .pointer("/original_info/width")
                    .or_else(|| media.pointer("/sizes/large/w"))
                    .and_then(Value::as_u64)
                    .map(|v| v as u32);
                let height = media
                    .pointer("/original_info/height")
                    .or_else(|| media.pointer("/sizes/large/h"))
                    .and_then(Value::as_u64)
                    .map(|v| v as u32);

                items.push(MediaItem {
                    index: (items.len() + 1) as u32,
                    kind: MediaKind::Image,
                    thumbnail: Some(orig_url.clone()),
                    live_photo_video_url: None,
                    streams: vec![MediaStream {
                        id: "image".to_string(),
                        url: orig_url,
                        audio_url: None,
                        ext: detect_photo_ext(raw_url),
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
            "video" | "animated_gif" => {
                let thumbnail = media
                    .get("media_url_https")
                    .or_else(|| media.get("media_url"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let duration = media
                    .pointer("/video_info/duration_millis")
                    .and_then(Value::as_f64)
                    .map(|ms| ms / 1000.0);
                let variants = media
                    .pointer("/video_info/variants")
                    .and_then(Value::as_array);
                let mut streams = Vec::new();
                if let Some(variants) = variants {
                    for variant in variants {
                        let Some(variant_url) = variant.get("url").and_then(Value::as_str) else {
                            continue;
                        };
                        let content_type = variant
                            .get("content_type")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let is_hls = content_type.contains("mpegURL") || variant_url.contains(".m3u8");
                        let is_mp4 = content_type.contains("mp4") || variant_url.contains(".mp4");
                        if !is_hls && !is_mp4 {
                            continue;
                        }
                        let bitrate = variant.get("bitrate").and_then(Value::as_f64);
                        let (width, height) = parse_dimensions_from_video_url(variant_url);
                        let label = if let Some(h) = height {
                            format!("{h}p")
                        } else if is_hls {
                            "HLS".to_string()
                        } else if media_type == "animated_gif" {
                            "GIF".to_string()
                        } else {
                            "MP4".to_string()
                        };
                        let id = if is_hls {
                            "hls".to_string()
                        } else if let Some(br) = bitrate {
                            format!("mp4-{}", br as u64)
                        } else {
                            format!("mp4-{}", streams.len())
                        };
                        streams.push(MediaStream {
                            id,
                            url: variant_url.to_string(),
                            audio_url: None,
                            ext: "mp4".to_string(),
                            width,
                            height,
                            fps: None,
                            filesize: None,
                            duration,
                            bitrate,
                            label: Some(label),
                            vcodec: Some("h264".to_string()),
                            acodec: if media_type == "animated_gif" {
                                None
                            } else {
                                Some("aac".to_string())
                            },
                            is_hls,
                            http_headers: HashMap::new(),
                        });
                    }
                }
                // Prefer direct MP4 sorted by highest bitrate first, then HLS fallback.
                streams.sort_by(|a, b| {
                    a.is_hls.cmp(&b.is_hls).then_with(|| {
                        b.bitrate
                            .unwrap_or(0.0)
                            .partial_cmp(&a.bitrate.unwrap_or(0.0))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                });
                if !streams.is_empty() {
                    items.push(MediaItem {
                        index: (items.len() + 1) as u32,
                        kind: MediaKind::Video,
                        thumbnail,
                        live_photo_video_url: None,
                        streams,
                    });
                }
            }
            _ => {}
        }
    }

    if items.is_empty() {
        return Err(CoreError::Parse(
            "No video or photo media could be found in this X post".to_string(),
        ));
    }

    let thumbnail = items.first().and_then(|item| item.thumbnail.clone());
    Ok(MediaCollection {
        id: tweet_id.to_string(),
        platform: "twitter".to_string(),
        title,
        author,
        webpage_url: webpage_url.to_string(),
        thumbnail,
        current_index: selected_index.filter(|&idx| (idx as usize) <= items.len()),
        items,
        ..Default::default()
    })
}

pub fn to_orig_photo_url(raw: &str) -> String {
    let Ok(mut parsed) = Url::parse(raw) else {
        return raw.to_string();
    };
    let mut pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| k != "name")
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    pairs.push(("name".to_string(), "orig".to_string()));
    parsed.query_pairs_mut().clear().extend_pairs(pairs);
    parsed.to_string()
}

pub fn detect_photo_ext(raw: &str) -> String {
    if let Ok(parsed) = Url::parse(raw) {
        if let Some((_, fmt)) = parsed.query_pairs().find(|(k, _)| k == "format") {
            let lower = fmt.to_ascii_lowercase();
            if IMAGE_EXTS.contains(&lower.as_str()) {
                return if lower == "jpeg" {
                    "jpg".to_string()
                } else {
                    lower
                };
            }
        }
        if let Some(ext) = parsed
            .path()
            .rsplit('/')
            .next()
            .and_then(|file| file.rsplit_once('.'))
            .map(|(_, ext)| ext.to_ascii_lowercase())
        {
            if IMAGE_EXTS.contains(&ext.as_str()) {
                return if ext == "jpeg" { "jpg".to_string() } else { ext };
            }
        }
    }
    "jpg".to_string()
}

fn parse_dimensions_from_video_url(video_url: &str) -> (Option<u32>, Option<u32>) {
    for segment in video_url.split('/') {
        if let Some((w, h)) = segment.split_once('x') {
            if let (Ok(width), Ok(height)) = (w.parse::<u32>(), h.parse::<u32>()) {
                if width > 0 && height > 0 {
                    return (Some(width), Some(height));
                }
            }
        }
    }
    (None, None)
}

fn format_tweet_title(author: Option<&str>, raw_text: &str, tweet_id: &str) -> String {
    let single_line = raw_text.replace('\n', " ");
    let cleaned_words: Vec<&str> = single_line
        .split_whitespace()
        .filter(|token| !token.starts_with("https://t.co/") && !token.starts_with("http://t.co/"))
        .collect();
    let cleaned = cleaned_words.join(" ");
    let truncated: String = if cleaned.chars().count() > 72 {
        let head: String = cleaned.chars().take(71).collect();
        format!("{head}…")
    } else {
        cleaned
    };

    match (author.filter(|a| !a.trim().is_empty()), truncated.is_empty()) {
        (Some(uploader), false) => format!("{uploader} - {truncated}"),
        (Some(uploader), true) => format!("{uploader} - {tweet_id}"),
        (None, false) => truncated,
        (None, true) => tweet_id.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_x_and_twitter_urls_including_photo_index() {
        let p1 = parse_tweet_url("https://x.com/GlitterPixely/status/2126336692827070811").unwrap();
        assert_eq!(p1.tweet_id, "2126336692827070811");
        assert_eq!(p1.selected_index, None);

        let p2 = parse_tweet_url("https://x.com/GlitterPixely/status/2126336692827070811/photo/2")
            .unwrap();
        assert_eq!(p2.selected_index, Some(2));

        let p3 = parse_tweet_url("https://mobile.twitter.com/i/web/status/1234567890").unwrap();
        assert_eq!(p3.tweet_id, "1234567890");

        assert!(parse_tweet_url("https://example.com/user/status/123").is_none());
    }

    #[test]
    fn upgrades_photo_url_to_orig_and_detects_format() {
        assert_eq!(
            to_orig_photo_url("https://pbs.twimg.com/media/SingleImg.jpg"),
            "https://pbs.twimg.com/media/SingleImg.jpg?name=orig"
        );
        assert_eq!(
            to_orig_photo_url("https://pbs.twimg.com/media/OnlyPic?format=png&name=small"),
            "https://pbs.twimg.com/media/OnlyPic?format=png&name=orig"
        );
        assert_eq!(
            detect_photo_ext("https://pbs.twimg.com/media/OnlyPic?format=png&name=small"),
            "png"
        );
        assert_eq!(
            detect_photo_ext("https://pbs.twimg.com/media/SingleImg.jpeg"),
            "jpg"
        );
    }

    #[test]
    fn parses_graphql_multi_photo_and_quoted_media_and_tombstone() {
        let parsed = ParsedTweetUrl {
            tweet_id: "2126336692827070811".to_string(),
            selected_index: Some(2),
        };
        let graphql = serde_json::json!({
            "tweetResult": {
                "result": {
                    "__typename": "Tweet",
                    "core": { "user_results": { "result": { "legacy": { "name": "Glitter Gal" } } } },
                    "legacy": {
                        "full_text": "Back to these\nRaw output https://t.co/wgkeRdUPKA",
                        "extended_entities": {
                            "media": [
                                {
                                    "type": "photo",
                                    "media_url_https": "https://pbs.twimg.com/media/Photo1.jpg",
                                    "original_info": { "width": 2048, "height": 1536 }
                                },
                                {
                                    "type": "video",
                                    "media_url_https": "https://pbs.twimg.com/thumb.jpg",
                                    "video_info": {
                                        "duration_millis": 5000,
                                        "variants": [
                                            { "content_type": "application/x-mpegURL", "url": "https://video.twimg.com/pl.m3u8" },
                                            { "bitrate": 832000, "content_type": "video/mp4", "url": "https://video.twimg.com/ext_tw_video/1/pu/vid/720x1280/clip.mp4" },
                                            { "bitrate": 2176000, "content_type": "video/mp4", "url": "https://video.twimg.com/ext_tw_video/1/pu/vid/1080x1920/hd.mp4" }
                                        ]
                                    }
                                }
                            ]
                        }
                    }
                }
            }
        });

        let col = parse_graphql_tweet_response(
            &graphql,
            "https://x.com/GlitterPixely/status/2126336692827070811/video/2",
            &parsed,
            false,
        )
        .unwrap();

        assert_eq!(col.title, "Glitter Gal - Back to these Raw output");
        assert_eq!(col.current_index, Some(2));
        assert_eq!(col.items.len(), 2);
        assert_eq!(col.items[0].kind, MediaKind::Image);
        assert_eq!(
            col.items[0].streams[0].url,
            "https://pbs.twimg.com/media/Photo1.jpg?name=orig"
        );
        assert_eq!(col.items[1].kind, MediaKind::Video);
        assert_eq!(col.items[1].streams[0].height, Some(1920));
        assert!(!col.items[1].streams[0].is_hls);
        assert!(col.items[1].streams.last().unwrap().is_hls);

        // Anonymous bare tombstone asks for login.
        let tombstone = serde_json::json!({ "tweetResult": { "result": { "__typename": "TweetTombstone" } } });
        let err = parse_graphql_tweet_response(&tombstone, "https://x.com/a/status/1", &parsed, false)
            .unwrap_err();
        assert!(matches!(err, CoreError::AuthRequired(_)));
    }

    #[test]
    fn parses_syndication_response_with_quoted_photos() {
        let parsed = ParsedTweetUrl {
            tweet_id: "2126336692827070811".to_string(),
            selected_index: None,
        };
        let syndication = serde_json::json!({
            "text": "Look at this!",
            "user": { "name": "Alice" },
            "quoted_tweet": {
                "mediaDetails": [
                    {
                        "type": "photo",
                        "media_url_https": "https://pbs.twimg.com/media/Quoted1.jpg",
                        "original_info": { "width": 1200, "height": 900 }
                    }
                ]
            }
        });

        let col = parse_syndication_tweet(
            &syndication,
            "https://x.com/alice/status/2126336692827070811",
            &parsed,
        )
        .unwrap();
        assert_eq!(col.items.len(), 1);
        assert_eq!(
            col.items[0].streams[0].url,
            "https://pbs.twimg.com/media/Quoted1.jpg?name=orig"
        );
    }
}
