use crate::cookie::has_cookie;
use crate::error::CoreError;
use crate::extractor::{ExtractContext, ExtractFuture, SiteExtractor};
use crate::model::{MediaCollection, MediaItem, MediaKind, MediaStream};
use crate::transfer::{build_http_client, build_no_redirect_http_client};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use url::Url;

const INSTAGRAM_BASE_URL: &str = "https://www.instagram.com/";
const INSTAGRAM_GRAPHQL_URL: &str = "https://www.instagram.com/api/graphql";
const INSTAGRAM_WEB_APP_ID: &str = "936619743392459";
const INSTAGRAM_IOS_APP_ID: &str = "124024574287414";
const INSTAGRAM_ASBD_ID: &str = "359341";
const INSTAGRAM_LOGGED_OUT_DOC_ID: &str = "27130156389949648";
const INSTAGRAM_FRIENDLY_NAME: &str = "PolarisLoggedOutDesktopWWWPostRootContentQuery";

const INSTAGRAM_DESKTOP_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/146.0.0.0 Safari/537.36";
const INSTAGRAM_SEC_CH_UA: &str =
    "\"Chromium\";v=\"146\", \"Not-A.Brand\";v=\"24\", \"Google Chrome\";v=\"146\"";

const SHORTCODE_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

const IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "avif"];

const INSTAGRAM_WEBVIEW_SCRIPT: &str = r#"(function(){
  try {
    const loc = String(window.location && window.location.href || '');
    if (loc.includes('/accounts/login')) {
      return JSON.stringify({ loginRequired: true });
    }
    const scripts = Array.from(document.querySelectorAll('script[type="application/json"][data-sjs], script[data-sjs]'));
    for (const s of scripts) {
      const txt = s.textContent || '';
      if (txt.includes('if_not_gated_logged_out') || txt.includes('xdt_api__v1__media__shortcode__web_info')) {
        return JSON.stringify({ sjsJson: txt });
      }
    }
    const videoEl = document.querySelector('article video, main video, video');
    let videoUrl = null;
    if (videoEl) {
      const candidate = videoEl.currentSrc || videoEl.src || (videoEl.querySelector('source') && videoEl.querySelector('source').src) || null;
      if (candidate && candidate.startsWith('http')) {
        videoUrl = candidate;
      }
    }
    if (!videoUrl) {
      const ogVideo = document.querySelector('meta[property="og:video"], meta[property="og:video:secure_url"]');
      if (ogVideo && ogVideo.content && ogVideo.content.startsWith('http')) {
        videoUrl = ogVideo.content;
      }
    }
    const ogImage = document.querySelector('meta[property="og:image"]');
    const ogTitle = document.querySelector('meta[property="og:title"]');
    const images = Array.from(document.querySelectorAll('article img[src*="cdninstagram.com"], article img[src*="fbcdn.net"], main img[src*="cdninstagram.com"]'))
      .map(img => ({ src: img.src, width: img.naturalWidth || 0, height: img.naturalHeight || 0 }))
      .filter(i => i.src && !i.src.includes('s150x150') && !i.src.includes('p150x150'));
    if (videoUrl || images.length > 0) {
      return JSON.stringify({
        videoUrl: videoUrl,
        thumbnail: ogImage ? ogImage.content : null,
        title: (ogTitle && ogTitle.content) || document.title || '',
        images: images
      });
    }
    return '__SD_PENDING__';
  } catch (e) {
    return '__SD_PENDING__';
  }
})()"#;

pub struct InstagramExtractor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstagramPostKind {
    Post,
    Reel,
    Tv,
}

impl InstagramPostKind {
    fn path_segment(self) -> &'static str {
        match self {
            Self::Post => "p",
            Self::Reel => "reel",
            Self::Tv => "tv",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedInstagramUrl {
    Post {
        kind: InstagramPostKind,
        shortcode: String,
        selected_index: Option<u32>,
    },
    ShareLink,
    Story {
        username: String,
        story_id: Option<String>,
    },
}

fn is_instagram_host(host: &str) -> bool {
    matches!(
        host,
        "instagram.com"
            | "www.instagram.com"
            | "m.instagram.com"
            | "instagr.am"
            | "www.instagr.am"
            | "ddinstagram.com"
            | "www.ddinstagram.com"
            | "vxinstagram.com"
            | "www.vxinstagram.com"
    )
}

fn is_valid_shortcode(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value.bytes().all(|b| SHORTCODE_ALPHABET.contains(&b))
}

fn is_digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
}

pub fn parse_instagram_url(raw: &str) -> Option<ParsedInstagramUrl> {
    let parsed = Url::parse(raw).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if !is_instagram_host(&host) {
        return None;
    }

    let segments: Vec<&str> = parsed
        .path_segments()?
        .filter(|s| !s.is_empty())
        .collect();

    if segments.is_empty() {
        return None;
    }

    if segments[0].eq_ignore_ascii_case("share") && segments.len() >= 2 {
        return Some(ParsedInstagramUrl::ShareLink);
    }

    if segments[0].eq_ignore_ascii_case("stories") && segments.len() >= 2 {
        let username = segments[1].to_string();
        let story_id = segments
            .get(2)
            .copied()
            .filter(|s| is_digits(s))
            .map(str::to_string);
        if username.eq_ignore_ascii_case("highlights") && story_id.is_none() {
            return None;
        }
        return Some(ParsedInstagramUrl::Story { username, story_id });
    }

    let selected_index = parsed
        .query_pairs()
        .find(|(k, _)| k == "img_index")
        .and_then(|(_, v)| v.parse::<u32>().ok())
        .filter(|&n| n > 0);

    // Match `/p/{code}`, `/reel/{code}`, `/reels/{code}`, `/tv/{code}`
    // or `/{username}/p/{code}`, `/{username}/reel/{code}`, etc.
    let candidates: &[(&str, &str)] = match segments.as_slice() {
        [kind, code, ..] => &[(kind, code)],
        _ => &[],
    };
    let mut matched = parse_kind_and_code(candidates);
    if matched.is_none() && segments.len() >= 3 && !segments[0].eq_ignore_ascii_case("share") {
        matched = parse_kind_and_code(&[(segments[1], segments[2])]);
    }

    let (kind, shortcode) = matched?;
    Some(ParsedInstagramUrl::Post {
        kind,
        shortcode: shortcode.to_string(),
        selected_index,
    })
}

fn parse_kind_and_code<'a>(pairs: &[(&'a str, &'a str)]) -> Option<(InstagramPostKind, &'a str)> {
    for &(kind_seg, code) in pairs {
        if kind_seg.eq_ignore_ascii_case("reels") && code.eq_ignore_ascii_case("audio") {
            continue;
        }
        let kind = match kind_seg.to_ascii_lowercase().as_str() {
            "p" => InstagramPostKind::Post,
            "reel" | "reels" => InstagramPostKind::Reel,
            "tv" => InstagramPostKind::Tv,
            _ => continue,
        };
        if is_valid_shortcode(code) {
            return Some((kind, code));
        }
    }
    None
}

pub fn is_instagram_url(raw: &str) -> bool {
    parse_instagram_url(raw).is_some()
}

/// Converts an Instagram base64 shortcode to its numeric media primary key (`pk`).
pub fn shortcode_to_pk(shortcode: &str) -> Option<u128> {
    let trimmed = if shortcode.len() > 28 {
        &shortcode[..shortcode.len() - 28]
    } else {
        shortcode
    };
    if trimmed.is_empty() {
        return None;
    }
    let mut value: u128 = 0;
    for byte in trimmed.bytes() {
        let digit = SHORTCODE_ALPHABET.iter().position(|&c| c == byte)? as u128;
        value = value.checked_mul(64)?.checked_add(digit)?;
    }
    Some(value)
}

/// Converts a numeric media `pk` (optionally suffixed with `_{user_id}`) back to an Instagram shortcode.
pub fn pk_to_shortcode(pk: &str) -> Option<String> {
    let primary = pk.split('_').next()?.trim();
    let mut num = primary.parse::<u128>().ok()?;
    if num == 0 {
        return Some("A".to_string());
    }
    let mut chars = Vec::new();
    while num > 0 {
        let rem = (num % 64) as usize;
        chars.push(SHORTCODE_ALPHABET[rem] as char);
        num /= 64;
    }
    chars.reverse();
    Some(chars.into_iter().collect())
}

impl SiteExtractor for InstagramExtractor {
    fn name(&self) -> &'static str {
        "instagram"
    }

    fn can_handle(&self, url: &str) -> bool {
        is_instagram_url(url)
    }

    fn extract<'a>(&'a self, url: &'a str, ctx: &'a ExtractContext) -> ExtractFuture<'a> {
        Box::pin(async move {
            let cookies = ctx
                .resolve_cookies(url)
                .await
                .or(ctx.resolve_cookies(INSTAGRAM_BASE_URL).await);

            let mut target_url = url.to_string();
            let mut parsed = parse_instagram_url(&target_url).ok_or_else(|| {
                CoreError::InvalidUrl("无效的 Instagram 链接".to_string())
            })?;

            if matches!(parsed, ParsedInstagramUrl::ShareLink) {
                target_url =
                    resolve_share_link(&target_url, &ctx.proxy, cookies.as_deref()).await;
                parsed = parse_instagram_url(&target_url).ok_or_else(|| {
                    CoreError::AuthRequired(
                        "无法展开该 Instagram 分享链接，请登录 Instagram 后重试".to_string(),
                    )
                })?;
                if matches!(parsed, ParsedInstagramUrl::ShareLink) {
                    return Err(CoreError::AuthRequired(
                        "Instagram 分享链接需要登录后才能展开，请使用内置浏览器登录 Instagram 后重试"
                            .to_string(),
                    ));
                }
            }

            match parsed {
                ParsedInstagramUrl::Post {
                    kind,
                    shortcode,
                    selected_index,
                } => {
                    extract_post(
                        kind,
                        &shortcode,
                        selected_index,
                        &target_url,
                        cookies.as_deref(),
                        ctx,
                    )
                    .await
                }
                ParsedInstagramUrl::Story { username, story_id } => {
                    extract_story(&username, story_id.as_deref(), &target_url, cookies.as_deref(), ctx).await
                }
                ParsedInstagramUrl::ShareLink => Err(CoreError::InvalidUrl(
                    "无法识别该 Instagram 分享链接".to_string(),
                )),
            }
        })
    }
}

async fn resolve_share_link(raw_url: &str, proxy: &str, cookies: Option<&str>) -> String {
    let Ok(client) = build_no_redirect_http_client(proxy, INSTAGRAM_DESKTOP_UA) else {
        return raw_url.to_string();
    };

    let mut current = raw_url.to_string();
    for _ in 0..6 {
        let mut req = client
            .get(&current)
            .header(
                "Accept",
                "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            )
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("Sec-Fetch-Site", "none")
            .header("Sec-Fetch-Mode", "navigate")
            .header("Sec-Fetch-Dest", "document");
        if let Some(cookie_header) = cookies {
            req = req.header("Cookie", cookie_header);
        }
        let Ok(resp) = req.send().await else {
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
        if next.contains("/accounts/login") {
            break;
        }
        current = next;
        if let Some(parsed) = parse_instagram_url(&current) {
            if !matches!(parsed, ParsedInstagramUrl::ShareLink) {
                break;
            }
        }
    }
    current
}

#[derive(Default, Clone)]
struct CookieJarMap {
    entries: HashMap<String, String>,
}

impl CookieJarMap {
    fn from_header(header: &str) -> Self {
        let mut entries = HashMap::new();
        for part in header.split(';') {
            let Some((k, v)) = part.trim().split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            if !key.is_empty() && !val.is_empty() {
                entries.insert(key.to_string(), val.to_string());
            }
        }
        Self { entries }
    }

    fn absorb_set_cookies(&mut self, headers: &reqwest::header::HeaderMap) {
        for value in headers.get_all(reqwest::header::SET_COOKIE) {
            let Ok(raw) = value.to_str() else {
                continue;
            };
            let mut parts = raw.split(';');
            let Some(first) = parts.next() else {
                continue;
            };
            let Some((k, v)) = first.trim().split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            let expired = parts.any(|attr| {
                let lower = attr.trim().to_ascii_lowercase();
                lower == "max-age=0" || lower.starts_with("max-age=-")
            });
            if key.is_empty() {
                continue;
            }
            if expired || val.is_empty() || val == "\"\"" {
                self.entries.remove(key);
            } else {
                self.entries.insert(key.to_string(), val.to_string());
            }
        }
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.entries.get(name).map(String::as_str)
    }

    fn to_header_value(&self) -> Option<String> {
        if self.entries.is_empty() {
            return None;
        }
        let mut pairs: Vec<String> = self
            .entries
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        pairs.sort();
        Some(pairs.join("; "))
    }
}

async fn extract_post(
    kind: InstagramPostKind,
    shortcode: &str,
    selected_index: Option<u32>,
    _original_url: &str,
    user_cookies: Option<&str>,
    ctx: &ExtractContext,
) -> Result<MediaCollection, CoreError> {
    let media_id = shortcode_to_pk(shortcode)
        .ok_or_else(|| CoreError::InvalidUrl(format!("无法解码 Instagram 作品编号: {shortcode}")))?
        .to_string();
    let canonical_url = format!(
        "https://www.instagram.com/{}/{shortcode}/",
        kind.path_segment()
    );
    let referer_no_slash = format!(
        "https://www.instagram.com/{}/{shortcode}",
        kind.path_segment()
    );

    let client = build_http_client(&ctx.proxy, INSTAGRAM_DESKTOP_UA)?;
    let logged_in = has_cookie(user_cookies, "sessionid");

    // Tier 1: Authenticated Web/Mobile REST API when user has logged in via WebView.
    if logged_in {
        if let Some(cookie_header) = user_cookies {
            if let Some(collection) = fetch_via_authenticated_api(
                &client,
                &media_id,
                shortcode,
                &canonical_url,
                selected_index,
                cookie_header,
            )
            .await
            {
                return Ok(collection);
            }
        }
    }

    // Tier 2: Public logged-out GraphQL flow (works without login for public posts & reels).
    let mut auth_required_hint: Option<String> = None;
    let mut anon_jar = CookieJarMap::default();
    match fetch_via_public_graphql(
        &client,
        &media_id,
        shortcode,
        &canonical_url,
        &referer_no_slash,
        selected_index,
        &mut anon_jar,
    )
    .await
    {
        Ok(collection) => return Ok(collection),
        Err(GraphqlOutcome::AuthRequired(reason)) => {
            auth_required_hint = Some(reason);
        }
        Err(GraphqlOutcome::Unavailable(reason)) => {
            return Err(CoreError::Parse(reason));
        }
        Err(GraphqlOutcome::Fallback) => {}
    }

    if shortcode.len() > 28 && auth_required_hint.is_none() {
        auth_required_hint = Some(
            "该 Instagram 内容仅对已登录且关注该账号的用户可见，请登录 Instagram 后重试"
                .to_string(),
        );
    }

    // Tier 3: Direct SSR HTML `<script data-sjs>` fallback.
    let ssr_cookie_header = if logged_in {
        user_cookies.map(str::to_string)
    } else {
        anon_jar.to_header_value()
    };
    if let Some(collection) = fetch_via_ssr_html(
        &client,
        shortcode,
        &canonical_url,
        selected_index,
        ssr_cookie_header.as_deref(),
    )
    .await
    {
        return Ok(collection);
    }

    // Tier 4: Native offscreen WebView fallback (uses the live WKWebView / Android WebView session).
    if let Ok(raw_payload) = ctx
        .bridge
        .fetch_via_webview(canonical_url.clone(), INSTAGRAM_WEBVIEW_SCRIPT.to_string())
        .await
    {
        if !raw_payload.trim().is_empty() {
            match parse_webview_payload(&raw_payload, shortcode, &canonical_url, selected_index) {
                Ok(collection) => return Ok(collection),
                Err(CoreError::AuthRequired(msg)) => {
                    if auth_required_hint.is_none() {
                        auth_required_hint = Some(msg);
                    }
                }
                Err(_) => {}
            }
        }
    }

    if let Some(reason) = auth_required_hint {
        return Err(CoreError::AuthRequired(reason));
    }

    Err(CoreError::AuthRequired(
        "无法读取该 Instagram 内容，可能需要登录或触发了匿名访问限流，请打开内置浏览器登录 Instagram 后重试"
            .to_string(),
    ))
}

async fn extract_story(
    username: &str,
    story_id: Option<&str>,
    target_url: &str,
    user_cookies: Option<&str>,
    ctx: &ExtractContext,
) -> Result<MediaCollection, CoreError> {
    let Some(cookie_header) = user_cookies.filter(|c| has_cookie(Some(c), "sessionid")) else {
        return Err(CoreError::AuthRequired(
            "Instagram 快拍（Stories）需要登录后才能下载，请使用内置浏览器登录 Instagram 后重试"
                .to_string(),
        ));
    };

    let client = build_http_client(&ctx.proxy, INSTAGRAM_DESKTOP_UA)?;
    let jar = CookieJarMap::from_header(cookie_header);

    let reel_id = if username.eq_ignore_ascii_case("highlights") {
        let Some(hid) = story_id else {
            return Err(CoreError::InvalidUrl("缺少 Instagram 精选集 ID".to_string()));
        };
        format!("highlight:{hid}")
    } else {
        // Resolve user pk via web_profile_info endpoint.
        let profile_url = format!(
            "https://www.instagram.com/api/v1/users/web_profile_info/?username={username}"
        );
        let mut req = client
            .get(&profile_url)
            .header("X-IG-App-ID", INSTAGRAM_WEB_APP_ID)
            .header("X-ASBD-ID", INSTAGRAM_ASBD_ID)
            .header("X-IG-WWW-Claim", "0")
            .header("Origin", "https://www.instagram.com")
            .header("Referer", target_url)
            .header("Accept", "*/*")
            .header("Cookie", cookie_header);
        if let Some(csrf) = jar.get("csrftoken") {
            req = req.header("X-CSRFToken", csrf);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("Instagram 用户信息请求失败: {e}")))?;
        let json: Value = resp
            .json()
            .await
            .map_err(|_| CoreError::AuthRequired("Instagram 登录会话可能已失效，请重新登录".to_string()))?;
        let Some(uid) = json.pointer("/data/user/id").and_then(Value::as_str) else {
            return Err(CoreError::AuthRequired(
                "无法获取 Instagram 用户快拍，请确认已登录并有权查看".to_string(),
            ));
        };
        uid.to_string()
    };

    let reels_url = format!(
        "https://www.instagram.com/api/v1/feed/reels_media/?reel_ids={reel_id}"
    );
    let mut req = client
        .get(&reels_url)
        .header("X-IG-App-ID", INSTAGRAM_WEB_APP_ID)
        .header("X-ASBD-ID", INSTAGRAM_ASBD_ID)
        .header("X-IG-WWW-Claim", "0")
        .header("Origin", "https://www.instagram.com")
        .header("Referer", target_url)
        .header("Accept", "*/*")
        .header("Cookie", cookie_header);
    if let Some(csrf) = jar.get("csrftoken") {
        req = req.header("X-CSRFToken", csrf);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| CoreError::Network(format!("Instagram 快拍请求失败: {e}")))?;
    if !resp.status().is_success() {
        return Err(CoreError::AuthRequired(
            "Instagram 快拍需要重新登录验证后才能访问".to_string(),
        ));
    }
    let json: Value = resp
        .json()
        .await
        .map_err(|e| CoreError::Parse(format!("Invalid Instagram story JSON: {e}")))?;
    let Some(reel) = json.pointer(&format!("/reels/{reel_id}")).or_else(|| {
        json.get("reels")
            .and_then(Value::as_object)
            .and_then(|map| map.values().next())
    }) else {
        return Err(CoreError::AuthRequired(
            "未找到可用的 Instagram 快拍，可能已过期或需要登录".to_string(),
        ));
    };

    let raw_items = reel
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let filtered_items: Vec<Value> = if let Some(target_sid) = story_id {
        if username.eq_ignore_ascii_case("highlights") {
            raw_items
        } else {
            let matching: Vec<Value> = raw_items
                .iter()
                .filter(|item| {
                    item.get("pk")
                        .and_then(value_as_string)
                        .is_some_and(|pk| pk == target_sid)
                        || item
                            .get("id")
                            .and_then(Value::as_str)
                            .is_some_and(|id| id.split('_').next() == Some(target_sid))
                })
                .cloned()
                .collect();
            if matching.is_empty() {
                raw_items
            } else {
                matching
            }
        }
    } else {
        raw_items
    };

    let mut media_items = Vec::new();
    for entry in &filtered_items {
        if let Some(item) = extract_media_item(entry, (media_items.len() + 1) as u32) {
            media_items.push(item);
        }
    }
    if media_items.is_empty() {
        return Err(CoreError::Parse("该 Instagram 快拍中未找到可下载媒体".to_string()));
    }

    let author = reel
        .pointer("/user/username")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| {
            if username.eq_ignore_ascii_case("highlights") {
                None
            } else {
                Some(username.to_string())
            }
        });
    let title = reel
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            let label = author.as_deref().unwrap_or(username);
            format!("Story by {label}")
        });
    let thumbnail = media_items.first().and_then(|item| item.thumbnail.clone());

    Ok(MediaCollection {
        id: story_id.unwrap_or(username).to_string(),
        platform: "instagram".to_string(),
        title,
        author,
        webpage_url: target_url.to_string(),
        thumbnail,
        current_index: None,
        items: media_items,
        ..Default::default()
    })
}

async fn fetch_via_authenticated_api(
    client: &reqwest::Client,
    media_id: &str,
    shortcode: &str,
    canonical_url: &str,
    selected_index: Option<u32>,
    cookie_header: &str,
) -> Option<MediaCollection> {
    let jar = CookieJarMap::from_header(cookie_header);
    let endpoints = [
        (
            format!("https://www.instagram.com/api/v1/media/{media_id}/info/"),
            INSTAGRAM_WEB_APP_ID,
        ),
        (
            format!("https://i.instagram.com/api/v1/media/{media_id}/info/"),
            INSTAGRAM_IOS_APP_ID,
        ),
    ];

    for (endpoint, app_id) in endpoints {
        let mut req = client
            .get(&endpoint)
            .header("X-IG-App-ID", app_id)
            .header("X-ASBD-ID", INSTAGRAM_ASBD_ID)
            .header("X-IG-WWW-Claim", "0")
            .header("Origin", "https://www.instagram.com")
            .header("Referer", canonical_url)
            .header("Accept", "*/*")
            .header("Sec-Fetch-Site", "same-origin")
            .header("Sec-Fetch-Mode", "cors")
            .header("Sec-Fetch-Dest", "empty")
            .header("Cookie", cookie_header);
        if let Some(csrf) = jar.get("csrftoken") {
            req = req.header("X-CSRFToken", csrf);
        }

        let Ok(resp) = req.send().await else {
            continue;
        };
        if resp.url().path().starts_with("/accounts/login") || !resp.status().is_success() {
            continue;
        }
        let Ok(json) = resp.json::<Value>().await else {
            continue;
        };
        if let Some(product) = json.pointer("/items/0") {
            if let Ok(collection) =
                parse_product_info(product, shortcode, canonical_url, selected_index)
            {
                return Some(collection);
            }
        }
    }

    None
}

enum GraphqlOutcome {
    AuthRequired(String),
    Unavailable(String),
    Fallback,
}

async fn fetch_via_public_graphql(
    client: &reqwest::Client,
    media_id: &str,
    shortcode: &str,
    canonical_url: &str,
    referer_no_slash: &str,
    selected_index: Option<u32>,
    jar: &mut CookieJarMap,
) -> Result<MediaCollection, GraphqlOutcome> {
    // 1. Bootstrap anonymous session cookies (`csrftoken`, `datr`, `ig_did`, `mid`) and LSD token.
    let init_resp = client
        .get(INSTAGRAM_BASE_URL)
        .header(
            "Accept",
            "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,*/*;q=0.8",
        )
        .header("Accept-Language", "en-US,en;q=0.9")
        .header("Sec-Ch-Ua", INSTAGRAM_SEC_CH_UA)
        .header("Sec-Ch-Ua-Mobile", "?0")
        .header("Sec-Ch-Ua-Platform", "\"macOS\"")
        .header("Sec-Fetch-Site", "none")
        .header("Sec-Fetch-Mode", "navigate")
        .header("Sec-Fetch-Dest", "document")
        .send()
        .await
        .map_err(|_| GraphqlOutcome::Fallback)?;

    jar.absorb_set_cookies(init_resp.headers());
    let init_html = init_resp.text().await.unwrap_or_default();
    let lsd_token = extract_lsd_token(&init_html).unwrap_or_else(|| "AVqbxe3J_YA".to_string());

    // 2. Check post accessibility ruling & receive `ig_nrcb` cookie.
    let ruling_url = format!(
        "https://www.instagram.com/api/v1/web/get_ruling_for_content/?content_type=MEDIA&target_id={media_id}"
    );
    let mut ruling_req = client
        .get(&ruling_url)
        .header("X-IG-App-ID", INSTAGRAM_WEB_APP_ID)
        .header("X-ASBD-ID", INSTAGRAM_ASBD_ID)
        .header("X-IG-WWW-Claim", "0")
        .header("Origin", "https://www.instagram.com")
        .header("Referer", INSTAGRAM_BASE_URL)
        .header("Accept", "*/*")
        .header("Accept-Language", "en-US,en;q=0.9")
        .header("Sec-Ch-Ua", INSTAGRAM_SEC_CH_UA)
        .header("Sec-Ch-Ua-Mobile", "?0")
        .header("Sec-Ch-Ua-Platform", "\"macOS\"")
        .header("Sec-Fetch-Site", "same-origin")
        .header("Sec-Fetch-Mode", "cors")
        .header("Sec-Fetch-Dest", "empty");
    if let Some(cookie_header) = jar.to_header_value() {
        ruling_req = ruling_req.header("Cookie", cookie_header);
    }

    let mut ruling_json = Value::Null;
    if let Ok(ruling_resp) = ruling_req.send().await {
        jar.absorb_set_cookies(ruling_resp.headers());
        if let Ok(parsed) = ruling_resp.json::<Value>().await {
            ruling_json = parsed;
        }
    }

    // 3. Query Polaris logged-out desktop GraphQL endpoint.
    let variables = serde_json::json!({ "media_id": media_id }).to_string();
    let form_params = [
        ("lsd", lsd_token.as_str()),
        ("fb_api_caller_class", "RelayModern"),
        ("fb_api_req_friendly_name", INSTAGRAM_FRIENDLY_NAME),
        ("server_timestamps", "true"),
        ("variables", variables.as_str()),
        ("doc_id", INSTAGRAM_LOGGED_OUT_DOC_ID),
    ];

    let mut gql_req = client
        .post(INSTAGRAM_GRAPHQL_URL)
        .header("X-IG-App-ID", INSTAGRAM_WEB_APP_ID)
        .header("X-ASBD-ID", INSTAGRAM_ASBD_ID)
        .header("X-IG-WWW-Claim", "0")
        .header("Origin", "https://www.instagram.com")
        .header("Referer", referer_no_slash)
        .header("Accept", "*/*")
        .header("Accept-Language", "en-US,en;q=0.9")
        .header("Sec-Ch-Ua", INSTAGRAM_SEC_CH_UA)
        .header("Sec-Ch-Ua-Mobile", "?0")
        .header("Sec-Ch-Ua-Platform", "\"macOS\"")
        .header("Sec-Fetch-Site", "same-origin")
        .header("Sec-Fetch-Mode", "cors")
        .header("Sec-Fetch-Dest", "empty")
        .header("X-FB-Friendly-Name", INSTAGRAM_FRIENDLY_NAME)
        .header("X-FB-LSD", &lsd_token)
        .header("X-Requested-With", "XMLHttpRequest")
        .form(&form_params);

    if let Some(csrf) = jar.get("csrftoken") {
        gql_req = gql_req.header("X-CSRFToken", csrf);
    }
    if let Some(cookie_header) = jar.to_header_value() {
        gql_req = gql_req.header("Cookie", cookie_header);
    }

    let gql_resp = gql_req.send().await.map_err(|_| GraphqlOutcome::Fallback)?;
    if gql_resp.status().is_success() {
        if let Ok(json) = gql_resp.json::<Value>().await {
            if let Some(product) = json.pointer("/data/xig_polaris_media/if_not_gated_logged_out") {
                if product.is_object() {
                    if let Ok(collection) =
                        parse_product_info(product, shortcode, canonical_url, selected_index)
                    {
                        return Ok(collection);
                    }
                }
            }
        }
    }

    if let Some(ruling_msg) = format_ruling_error(&ruling_json) {
        if is_audience_or_login_ruling(&ruling_msg) {
            return Err(GraphqlOutcome::AuthRequired(format!(
                "{ruling_msg}，请使用内置浏览器登录 Instagram 后重试"
            )));
        }
        return Err(GraphqlOutcome::Unavailable(ruling_msg));
    }

    Err(GraphqlOutcome::Fallback)
}

async fn fetch_via_ssr_html(
    client: &reqwest::Client,
    shortcode: &str,
    canonical_url: &str,
    selected_index: Option<u32>,
    cookie_header: Option<&str>,
) -> Option<MediaCollection> {
    let page_url = format!("https://www.instagram.com/p/{shortcode}/");
    let mut req = client
        .get(&page_url)
        .header(
            "Accept",
            "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
        )
        .header("Accept-Language", "en-US,en;q=0.9")
        .header("Sec-Ch-Ua", INSTAGRAM_SEC_CH_UA)
        .header("Sec-Ch-Ua-Mobile", "?0")
        .header("Sec-Ch-Ua-Platform", "\"macOS\"")
        .header("Sec-Fetch-Site", "none")
        .header("Sec-Fetch-Mode", "navigate")
        .header("Sec-Fetch-Dest", "document");
    if let Some(cookies) = cookie_header {
        req = req.header("Cookie", cookies);
    }
    let resp = req.send().await.ok()?;
    if resp.url().path().starts_with("/accounts/login") || !resp.status().is_success() {
        return None;
    }
    let html = resp.text().await.ok()?;
    let product = extract_product_from_sjs_html(&html)?;
    parse_product_info(&product, shortcode, canonical_url, selected_index).ok()
}

pub fn extract_lsd_token(html: &str) -> Option<String> {
    // Pattern 1: `<script ... id="__eqmc"...>{"l":"<token>",...}</script>`
    if let Some(id_pos) = html.find("id=\"__eqmc\"") {
        let after = &html[id_pos..];
        if let Some(gt_pos) = after.find('>') {
            let body = &after[gt_pos + 1..];
            if let Some(end_pos) = body.find("</script>") {
                if let Ok(json) = serde_json::from_str::<Value>(body[..end_pos].trim()) {
                    if let Some(token) = json.get("l").and_then(Value::as_str) {
                        if !token.is_empty() {
                            return Some(token.to_string());
                        }
                    }
                }
            }
        }
    }

    // Pattern 2: `["LSD",[],{"token":"<token>"}`
    let marker = "[\"LSD\",[],{\"token\":\"";
    if let Some(pos) = html.find(marker) {
        let rest = &html[pos + marker.len()..];
        if let Some(end) = rest.find('"') {
            let token = &rest[..end];
            if !token.is_empty() {
                return Some(token.to_string());
            }
        }
    }

    None
}

fn format_ruling_error(ruling: &Value) -> Option<String> {
    let title = ruling
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let desc = ruling
        .get("description")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    match (title, desc) {
        (Some(t), Some(d)) => Some(format!("{t}: {d}")),
        (Some(t), None) => Some(t.to_string()),
        (None, Some(d)) => Some(d.to_string()),
        (None, None) => None,
    }
}

fn is_audience_or_login_ruling(message: &str) -> bool {
    let normalized = message.to_ascii_lowercase().replace('\u{2019}', "'");
    normalized.contains("restricted video")
        || normalized.contains("this content isn't available to everyone")
        || normalized.contains("it can't be seen by certain audiences")
        || normalized.contains("log in")
        || normalized.contains("must be")
}

/// Scans `<script ... data-sjs>{...}</script>` blocks in Instagram HTML for product media JSON.
pub fn extract_product_from_sjs_html(html: &str) -> Option<Value> {
    let mut cursor = 0usize;
    while let Some(rel) = html[cursor..].find("data-sjs") {
        let tag_pos = cursor + rel;
        let after_attr = &html[tag_pos..];
        let Some(gt_offset) = after_attr.find('>') else {
            break;
        };
        let body_start = tag_pos + gt_offset + 1;
        let Some(end_offset) = html[body_start..].find("</script>") else {
            break;
        };
        let payload = html[body_start..body_start + end_offset].trim();
        cursor = body_start + end_offset + "</script>".len();

        if !payload.starts_with('{') {
            continue;
        }
        if !payload.contains("if_not_gated_logged_out")
            && !payload.contains("xdt_api__v1__media__shortcode__web_info")
        {
            continue;
        }
        if let Ok(json) = serde_json::from_str::<Value>(payload) {
            if let Some(product) = find_product_in_json(&json) {
                return Some(product);
            }
        }
    }
    None
}

fn find_product_in_json(value: &Value) -> Option<Value> {
    match value {
        Value::Object(map) => {
            if let Some(media) = map.get("xig_polaris_media") {
                if let Some(prod) = media.get("if_not_gated_logged_out") {
                    if prod.is_object() {
                        return Some(prod.clone());
                    }
                }
            }
            if let Some(web_info) = map.get("xdt_api__v1__media__shortcode__web_info") {
                if let Some(item) = web_info.pointer("/items/0") {
                    if item.is_object() {
                        return Some(item.clone());
                    }
                }
            }
            for child in map.values() {
                if let Some(found) = find_product_in_json(child) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(items) => {
            for child in items {
                if let Some(found) = find_product_in_json(child) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn parse_webview_payload(
    raw: &str,
    shortcode: &str,
    canonical_url: &str,
    selected_index: Option<u32>,
) -> Result<MediaCollection, CoreError> {
    let payload: Value = serde_json::from_str(raw)
        .map_err(|e| CoreError::Parse(format!("Invalid Instagram WebView payload: {e}")))?;

    if payload
        .get("loginRequired")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return Err(CoreError::AuthRequired(
            "Instagram 需要登录后才能访问该内容，请打开内置浏览器登录 Instagram 后重试"
                .to_string(),
        ));
    }

    if let Some(sjs_str) = payload.get("sjsJson").and_then(Value::as_str) {
        if let Ok(sjs_val) = serde_json::from_str::<Value>(sjs_str) {
            if let Some(product) = find_product_in_json(&sjs_val) {
                return parse_product_info(&product, shortcode, canonical_url, selected_index);
            }
        }
    }

    let title = payload
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("instagram"))
        .map(str::to_string)
        .unwrap_or_else(|| format!("Instagram {shortcode}"));
    let thumbnail = payload
        .get("thumbnail")
        .and_then(Value::as_str)
        .filter(|u| u.starts_with("http"))
        .map(str::to_string);

    let mut items = Vec::new();
    if let Some(video_url) = payload
        .get("videoUrl")
        .and_then(Value::as_str)
        .filter(|u| u.starts_with("http"))
    {
        items.push(MediaItem {
            index: 1,
            kind: MediaKind::Video,
            thumbnail: thumbnail.clone(),
            live_photo_video_url: None,
            streams: vec![MediaStream {
                id: "ig-webview-video".to_string(),
                url: video_url.to_string(),
                audio_url: None,
                ext: "mp4".to_string(),
                width: None,
                height: None,
                fps: None,
                filesize: None,
                duration: None,
                bitrate: None,
                label: Some("MP4".to_string()),
                vcodec: Some("h264".to_string()),
                acodec: Some("aac".to_string()),
                is_hls: false,
                http_headers: instagram_media_headers(),
            }],
        });
    } else if let Some(imgs) = payload.get("images").and_then(Value::as_array) {
        let mut seen = HashSet::new();
        for img in imgs {
            let Some(src) = img.get("src").and_then(Value::as_str) else {
                continue;
            };
            if !src.starts_with("http") || !seen.insert(src.to_string()) {
                continue;
            }
            let width = img.get("width").and_then(Value::as_u64).filter(|&w| w > 0).map(|w| w as u32);
            let height = img.get("height").and_then(Value::as_u64).filter(|&h| h > 0).map(|h| h as u32);
            let ext = infer_image_ext(src);
            items.push(MediaItem {
                index: (items.len() + 1) as u32,
                kind: MediaKind::Image,
                thumbnail: Some(src.to_string()),
                live_photo_video_url: None,
                streams: vec![MediaStream {
                    id: format!("ig-img-{}", items.len() + 1),
                    url: src.to_string(),
                    audio_url: None,
                    ext,
                    width,
                    height,
                    fps: None,
                    filesize: None,
                    duration: None,
                    bitrate: None,
                    label: format_resolution_label(width, height).or_else(|| Some("原图".into())),
                    vcodec: None,
                    acodec: None,
                    is_hls: false,
                    http_headers: instagram_media_headers(),
                }],
            });
        }
    }

    if items.is_empty() {
        return Err(CoreError::Parse("WebView 中未发现 Instagram 媒体".to_string()));
    }

    let current_index = selected_index.filter(|&idx| (idx as usize) <= items.len());
    Ok(MediaCollection {
        id: shortcode.to_string(),
        platform: "instagram".to_string(),
        title,
        author: None,
        webpage_url: canonical_url.to_string(),
        thumbnail: thumbnail.or_else(|| items.first().and_then(|i| i.thumbnail.clone())),
        current_index,
        items,
        ..Default::default()
    })
}

/// Parses an Instagram `product_info` object (shared by REST `/api/v1/media/{id}/info/`,
/// Polaris GraphQL `xig_polaris_media.if_not_gated_logged_out`, and SSR `data-sjs` JSON).
pub fn parse_product_info(
    product: &Value,
    fallback_shortcode: &str,
    webpage_url: &str,
    selected_index: Option<u32>,
) -> Result<MediaCollection, CoreError> {
    let shortcode = product
        .get("code")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            product
                .get("pk")
                .and_then(value_as_string)
                .and_then(|pk| pk_to_shortcode(&pk))
        })
        .unwrap_or_else(|| fallback_shortcode.to_string());

    let author = product
        .pointer("/user/username")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            product
                .pointer("/user/full_name")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        });

    let mut items = Vec::new();
    if let Some(carousel) = product.get("carousel_media").and_then(Value::as_array) {
        for child in carousel {
            if let Some(item) = extract_media_item(child, (items.len() + 1) as u32) {
                items.push(item);
            }
        }
    }

    if items.is_empty() {
        if let Some(item) = extract_media_item(product, 1) {
            items.push(item);
        }
    }

    if items.is_empty() {
        return Err(CoreError::Parse(
            "Instagram 响应中未包含可下载的视频或图片".to_string(),
        ));
    }

    let is_carousel = items.len() > 1;
    let title = derive_title(product, author.as_deref(), &shortcode, is_carousel);
    let thumbnail = extract_best_image_candidate(product)
        .map(|c| c.url)
        .or_else(|| {
            product
                .get("display_uri")
                .or_else(|| product.get("display_url"))
                .and_then(Value::as_str)
                .filter(|u| u.starts_with("http"))
                .map(str::to_string)
        })
        .or_else(|| items.first().and_then(|i| i.thumbnail.clone()));

    let current_index = selected_index.filter(|&idx| (idx as usize) <= items.len());

    Ok(MediaCollection {
        id: shortcode,
        platform: "instagram".to_string(),
        title,
        author,
        webpage_url: webpage_url.to_string(),
        thumbnail,
        current_index,
        items,
        description: product
            .pointer("/caption/text")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        ..Default::default()
    })
}

fn derive_title(
    product: &Value,
    author: Option<&str>,
    shortcode: &str,
    is_carousel: bool,
) -> String {
    if let Some(explicit) = product
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return truncate_title(explicit, 90);
    }

    if let Some(caption) = product
        .pointer("/caption/text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let first_line = caption
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or(caption);
        return truncate_title(first_line, 90);
    }

    if let Some(user) = author {
        if is_carousel {
            return format!("Post by {user} [{shortcode}]");
        }
        return format!("Video by {user} [{shortcode}]");
    }

    format!("Instagram [{shortcode}]")
}

fn truncate_title(input: &str, max_chars: usize) -> String {
    let cleaned = input.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = cleaned.chars();
    let truncated: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{truncated}…")
    } else {
        truncated
    }
}

#[derive(Debug, Clone)]
struct ImageCandidate {
    url: String,
    width: Option<u32>,
    height: Option<u32>,
}

fn extract_best_image_candidate(media: &Value) -> Option<ImageCandidate> {
    let mut candidates = Vec::new();
    if let Some(arr) = media
        .pointer("/image_versions2/candidates")
        .and_then(Value::as_array)
    {
        for entry in arr {
            let Some(url) = entry
                .get("url")
                .and_then(Value::as_str)
                .filter(|u| u.starts_with("http"))
            else {
                continue;
            };
            let width = entry
                .get("width")
                .and_then(Value::as_u64)
                .filter(|&w| w > 0)
                .map(|w| w as u32);
            let height = entry
                .get("height")
                .and_then(Value::as_u64)
                .filter(|&h| h > 0)
                .map(|h| h as u32);
            candidates.push(ImageCandidate {
                url: url.to_string(),
                width,
                height,
            });
        }
    }

    if !candidates.is_empty() {
        return candidates.into_iter().max_by_key(|c| {
            let w = u64::from(c.width.unwrap_or(0));
            let h = u64::from(c.height.unwrap_or(0));
            w * h
        });
    }

    let fallback_url = media
        .get("display_uri")
        .or_else(|| media.get("display_url"))
        .and_then(Value::as_str)
        .filter(|u| u.starts_with("http"))?;

    let width = media
        .get("original_width")
        .and_then(Value::as_u64)
        .filter(|&w| w > 0)
        .map(|w| w as u32);
    let height = media
        .get("original_height")
        .and_then(Value::as_u64)
        .filter(|&h| h > 0)
        .map(|h| h as u32);

    Some(ImageCandidate {
        url: fallback_url.to_string(),
        width,
        height,
    })
}

fn extract_media_item(media: &Value, index: u32) -> Option<MediaItem> {
    let thumbnail = extract_best_image_candidate(media).map(|c| c.url);
    let duration = media.get("video_duration").and_then(Value::as_f64);
    let has_audio = media
        .get("has_audio")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let headers = instagram_media_headers();

    // 1. Collect progressive MP4 streams (`video_versions`) — H.264 + AAC muxed single file.
    let mut progressive_streams = Vec::new();
    let mut seen_urls = HashSet::new();
    if let Some(versions) = media.get("video_versions").and_then(Value::as_array) {
        for (idx, v) in versions.iter().enumerate() {
            let Some(url) = v
                .get("url")
                .and_then(Value::as_str)
                .filter(|u| u.starts_with("http"))
            else {
                continue;
            };
            if !seen_urls.insert(url.to_string()) {
                continue;
            }
            let width = v
                .get("width")
                .and_then(Value::as_u64)
                .filter(|&w| w > 0)
                .map(|w| w as u32);
            let height = v
                .get("height")
                .and_then(Value::as_u64)
                .filter(|&h| h > 0)
                .map(|h| h as u32);
            let format_id = v
                .get("id")
                .and_then(value_as_string)
                .or_else(|| v.get("type").and_then(value_as_string))
                .unwrap_or_else(|| format!("mp4-{}", idx + 1));

            progressive_streams.push(MediaStream {
                id: format!("ig-mp4-{format_id}"),
                url: url.to_string(),
                audio_url: None,
                ext: "mp4".to_string(),
                width,
                height,
                fps: None,
                filesize: None,
                duration,
                bitrate: None,
                label: format_resolution_label(width, height).or_else(|| Some("MP4".to_string())),
                vcodec: Some("h264".to_string()),
                acodec: if has_audio {
                    Some("aac".to_string())
                } else {
                    None
                },
                is_hls: false,
                http_headers: headers.clone(),
            });
        }
    }
    progressive_streams.sort_by(|a, b| {
        let area_a = u64::from(a.width.unwrap_or(0)) * u64::from(a.height.unwrap_or(0));
        let area_b = u64::from(b.width.unwrap_or(0)) * u64::from(b.height.unwrap_or(0));
        area_b.cmp(&area_a)
    });

    // 2. Collect DASH streams (`video_dash_manifest`).
    // Only prioritize MP4-native codecs (`avc1`/`hvc1`/`hev1`) because iOS `AVMutableComposition`
    // and Photos Library reject VP9/AV1 in MP4. Fall back to non-MP4-native DASH only if
    // progressive `video_versions` is empty.
    let mut compat_dash_streams = Vec::new();
    let mut other_dash_streams = Vec::new();
    if let Some(dash_xml) = media.get("video_dash_manifest").and_then(Value::as_str) {
        let (compat, other) = parse_dash_manifest_streams(dash_xml, duration, has_audio, &headers);
        compat_dash_streams = compat;
        other_dash_streams = other;
    }

    // 3. Fallback single `video_url` field (older GraphQL responses).
    if progressive_streams.is_empty() && compat_dash_streams.is_empty() && other_dash_streams.is_empty() {
        if let Some(video_url) = media
            .get("video_url")
            .and_then(Value::as_str)
            .filter(|u| u.starts_with("http"))
        {
            let width = media
                .pointer("/dimensions/width")
                .or_else(|| media.get("original_width"))
                .and_then(Value::as_u64)
                .filter(|&w| w > 0)
                .map(|w| w as u32);
            let height = media
                .pointer("/dimensions/height")
                .or_else(|| media.get("original_height"))
                .and_then(Value::as_u64)
                .filter(|&h| h > 0)
                .map(|h| h as u32);
            progressive_streams.push(MediaStream {
                id: "ig-video".to_string(),
                url: video_url.to_string(),
                audio_url: None,
                ext: "mp4".to_string(),
                width,
                height,
                fps: None,
                filesize: None,
                duration,
                bitrate: None,
                label: format_resolution_label(width, height).or_else(|| Some("MP4".to_string())),
                vcodec: Some("h264".to_string()),
                acodec: if has_audio {
                    Some("aac".to_string())
                } else {
                    None
                },
                is_hls: false,
                http_headers: headers.clone(),
            });
        }
    }

    let mut video_streams = Vec::new();
    // Put MP4-compatible DASH streams higher than progressive if they offer strictly higher
    // resolution (e.g. 1080p H.264 DASH vs 720p progressive), otherwise keep progressive first
    // for zero-mux instant compatibility.
    let best_prog_height = progressive_streams
        .first()
        .and_then(|s| s.height)
        .unwrap_or(0);
    let best_compat_height = compat_dash_streams
        .first()
        .and_then(|s| s.height)
        .unwrap_or(0);

    if best_compat_height > best_prog_height && best_compat_height >= 1080 {
        video_streams.extend(compat_dash_streams);
        video_streams.extend(progressive_streams);
    } else {
        video_streams.extend(progressive_streams);
        video_streams.extend(compat_dash_streams);
    }

    if video_streams.is_empty() {
        video_streams.extend(other_dash_streams);
    }

    if !video_streams.is_empty() {
        return Some(MediaItem {
            index,
            kind: MediaKind::Video,
            thumbnail,
            live_photo_video_url: None,
            streams: video_streams,
        });
    }

    // 4. Image-only item: pick the highest-resolution candidate.
    let best_image = extract_best_image_candidate(media)?;
    let ext = infer_image_ext(&best_image.url);
    Some(MediaItem {
        index,
        kind: MediaKind::Image,
        thumbnail: Some(best_image.url.clone()),
        live_photo_video_url: None,
        streams: vec![MediaStream {
            id: format!("ig-image-{index}"),
            url: best_image.url,
            audio_url: None,
            ext,
            width: best_image.width,
            height: best_image.height,
            fps: None,
            filesize: None,
            duration: None,
            bitrate: None,
            label: format_resolution_label(best_image.width, best_image.height)
                .or_else(|| Some("原图".to_string())),
            vcodec: None,
            acodec: None,
            is_hls: false,
            http_headers: headers,
        }],
    })
}

#[derive(Debug, Clone)]
struct DashRep {
    id: String,
    url: String,
    width: Option<u32>,
    height: Option<u32>,
    bandwidth: Option<u64>,
    filesize: Option<u64>,
    codecs: String,
    label: Option<String>,
    is_audio: bool,
}

fn parse_dash_manifest_streams(
    xml: &str,
    duration: Option<f64>,
    has_audio: bool,
    headers: &HashMap<String, String>,
) -> (Vec<MediaStream>, Vec<MediaStream>) {
    let reps = parse_dash_representations(xml);
    let best_audio = reps
        .iter()
        .filter(|r| r.is_audio)
        .max_by_key(|r| r.bandwidth.unwrap_or(0));

    let audio_url = if has_audio {
        best_audio.map(|a| a.url.clone())
    } else {
        None
    };
    let acodec = best_audio.map(|a| normalize_codec_label(&a.codecs));

    let mut compat = Vec::new();
    let mut other = Vec::new();
    let mut seen_urls = HashSet::new();

    for rep in reps.into_iter().filter(|r| !r.is_audio) {
        if !seen_urls.insert(rep.url.clone()) {
            continue;
        }
        let is_compat = is_mp4_compatible_video_codec(&rep.codecs);
        let codec_name = normalize_codec_label(&rep.codecs);
        let base_label = rep
            .label
            .clone()
            .or_else(|| format_resolution_label(rep.width, rep.height))
            .unwrap_or_else(|| "DASH".to_string());
        let label = if is_compat {
            base_label
        } else {
            format!("{base_label} ({codec_name})")
        };

        let stream = MediaStream {
            id: format!("ig-dash-{}", rep.id),
            url: rep.url,
            audio_url: audio_url.clone(),
            ext: "mp4".to_string(),
            width: rep.width,
            height: rep.height,
            fps: None,
            filesize: rep.filesize,
            duration,
            bitrate: rep.bandwidth.map(|b| b as f64),
            label: Some(label),
            vcodec: Some(codec_name),
            acodec: if audio_url.is_some() {
                acodec.clone()
            } else {
                None
            },
            is_hls: false,
            http_headers: headers.clone(),
        };

        if is_compat {
            compat.push(stream);
        } else {
            other.push(stream);
        }
    }

    let sort_desc = |list: &mut Vec<MediaStream>| {
        list.sort_by(|a, b| {
            let area_a = u64::from(a.width.unwrap_or(0)) * u64::from(a.height.unwrap_or(0));
            let area_b = u64::from(b.width.unwrap_or(0)) * u64::from(b.height.unwrap_or(0));
            area_b
                .cmp(&area_a)
                .then_with(|| {
                    b.bitrate
                        .unwrap_or(0.0)
                        .total_cmp(&a.bitrate.unwrap_or(0.0))
                })
        });
    };
    sort_desc(&mut compat);
    sort_desc(&mut other);

    (compat, other)
}

fn parse_dash_representations(xml: &str) -> Vec<DashRep> {
    let mut results = Vec::new();
    let mut cursor = 0usize;

    while let Some(rel) = xml[cursor..].find("<AdaptationSet") {
        let set_start = cursor + rel;
        let Some(open_end_rel) = xml[set_start..].find('>') else {
            break;
        };
        let set_open_tag = &xml[set_start..set_start + open_end_rel + 1];
        let set_content_type = xml_attr(set_open_tag, "contentType").unwrap_or_default();
        let set_mime = xml_attr(set_open_tag, "mimeType").unwrap_or_default();

        let body_start = set_start + open_end_rel + 1;
        let Some(close_rel) = xml[body_start..].find("</AdaptationSet>") else {
            break;
        };
        let set_body = &xml[body_start..body_start + close_rel];
        cursor = body_start + close_rel + "</AdaptationSet>".len();

        let mut rep_cursor = 0usize;
        while let Some(rep_rel) = set_body[rep_cursor..].find("<Representation") {
            let rep_start = rep_cursor + rep_rel;
            let Some(rep_open_end_rel) = set_body[rep_start..].find('>') else {
                break;
            };
            let rep_open_tag = &set_body[rep_start..rep_start + rep_open_end_rel + 1];
            let rep_body_start = rep_start + rep_open_end_rel + 1;
            let Some(rep_close_rel) = set_body[rep_body_start..].find("</Representation>") else {
                break;
            };
            let rep_body = &set_body[rep_body_start..rep_body_start + rep_close_rel];
            rep_cursor = rep_body_start + rep_close_rel + "</Representation>".len();

            let Some(raw_url) = extract_xml_tag_text(rep_body, "BaseURL") else {
                continue;
            };
            let url = unescape_xml_entities(&raw_url);
            if !url.starts_with("http") {
                continue;
            }

            let rep_mime = xml_attr(rep_open_tag, "mimeType").unwrap_or_else(|| set_mime.clone());
            let codecs = xml_attr(rep_open_tag, "codecs").unwrap_or_default();
            let is_audio = set_content_type.eq_ignore_ascii_case("audio")
                || rep_mime.to_ascii_lowercase().starts_with("audio/")
                || codecs.to_ascii_lowercase().starts_with("mp4a");

            let id = xml_attr(rep_open_tag, "id")
                .unwrap_or_else(|| format!("{}", results.len() + 1));
            let width = xml_attr(rep_open_tag, "width")
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|&w| w > 0);
            let height = xml_attr(rep_open_tag, "height")
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|&h| h > 0);
            let bandwidth = xml_attr(rep_open_tag, "bandwidth").and_then(|v| v.parse::<u64>().ok());
            let filesize =
                xml_attr(rep_open_tag, "FBContentLength").and_then(|v| v.parse::<u64>().ok());
            let label = xml_attr(rep_open_tag, "FBQualityLabel").filter(|s| !s.is_empty());

            results.push(DashRep {
                id,
                url,
                width,
                height,
                bandwidth,
                filesize,
                codecs,
                label,
                is_audio,
            });
        }
    }

    results
}

fn xml_attr(tag: &str, name: &str) -> Option<String> {
    let double_pat = format!("{name}=\"");
    if let Some(pos) = tag.find(&double_pat) {
        let rest = &tag[pos + double_pat.len()..];
        let end = rest.find('"')?;
        return Some(unescape_xml_entities(&rest[..end]));
    }
    let single_pat = format!("{name}='");
    if let Some(pos) = tag.find(&single_pat) {
        let rest = &tag[pos + single_pat.len()..];
        let end = rest.find('\'')?;
        return Some(unescape_xml_entities(&rest[..end]));
    }
    None
}

fn extract_xml_tag_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start = xml.find(&open)?;
    let after = &xml[start + open.len()..];
    let gt = after.find('>')?;
    let body = &after[gt + 1..];
    let end = body.find(&close)?;
    Some(body[..end].trim().to_string())
}

fn unescape_xml_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

fn is_mp4_compatible_video_codec(codecs: &str) -> bool {
    let lower = codecs.to_ascii_lowercase();
    lower.starts_with("avc1")
        || lower.starts_with("avc3")
        || lower.starts_with("hvc1")
        || lower.starts_with("hev1")
        || lower.starts_with("mp4v")
}

fn normalize_codec_label(codecs: &str) -> String {
    let lower = codecs.to_ascii_lowercase();
    if lower.starts_with("avc") {
        "h264".to_string()
    } else if lower.starts_with("hvc") || lower.starts_with("hev") {
        "hevc".to_string()
    } else if lower.starts_with("vp09") || lower.starts_with("vp9") {
        "vp9".to_string()
    } else if lower.starts_with("av01") {
        "av1".to_string()
    } else if lower.starts_with("mp4a") {
        "aac".to_string()
    } else if !lower.is_empty() {
        lower
    } else {
        "mp4".to_string()
    }
}

fn format_resolution_label(width: Option<u32>, height: Option<u32>) -> Option<String> {
    match (width, height) {
        (Some(w), Some(h)) if w > 0 && h > 0 => Some(format!("{}p", w.min(h))),
        (None, Some(h)) if h > 0 => Some(format!("{h}p")),
        (Some(w), None) if w > 0 => Some(format!("{w}p")),
        _ => None,
    }
}

fn infer_image_ext(raw_url: &str) -> String {
    if let Ok(parsed) = Url::parse(raw_url) {
        if let Some(last) = parsed.path_segments().and_then(|s| s.last()) {
            if let Some((_, ext)) = last.rsplit_once('.') {
                let lower = ext.to_ascii_lowercase();
                if IMAGE_EXTS.contains(&lower.as_str()) {
                    return if lower == "jpeg" {
                        "jpg".to_string()
                    } else {
                        lower
                    };
                }
            }
        }
    }
    "jpg".to_string()
}

fn instagram_media_headers() -> HashMap<String, String> {
    let mut headers = HashMap::new();
    headers.insert("Referer".to_string(), INSTAGRAM_BASE_URL.to_string());
    headers.insert("User-Agent".to_string(), INSTAGRAM_DESKTOP_UA.to_string());
    headers
}

fn value_as_string(v: &Value) -> Option<String> {
    if let Some(s) = v.as_str() {
        if !s.is_empty() {
            return Some(s.to_string());
        }
    } else if let Some(n) = v.as_u64() {
        return Some(n.to_string());
    } else if let Some(n) = v.as_i64() {
        return Some(n.to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_various_instagram_urls() {
        assert_eq!(
            parse_instagram_url(
                "https://www.instagram.com/reel/DgiJcKLxz3a/?gwpx=MWMxNnp0bnFvcTh0Yg=="
            ),
            Some(ParsedInstagramUrl::Post {
                kind: InstagramPostKind::Reel,
                shortcode: "DgiJcKLxz3a".to_string(),
                selected_index: None,
            })
        );
        assert_eq!(
            parse_instagram_url("https://www.instagram.com/p/DdWYGcgzWjW/?img_index=2"),
            Some(ParsedInstagramUrl::Post {
                kind: InstagramPostKind::Post,
                shortcode: "DdWYGcgzWjW".to_string(),
                selected_index: Some(2),
            })
        );
        assert_eq!(
            parse_instagram_url("https://www.instagram.com/thatdanielwu/reel/DgiJcKLxz3a/"),
            Some(ParsedInstagramUrl::Post {
                kind: InstagramPostKind::Reel,
                shortcode: "DgiJcKLxz3a".to_string(),
                selected_index: None,
            })
        );
        assert_eq!(
            parse_instagram_url("https://www.instagram.com/reels/Cop84x6u7CP/"),
            Some(ParsedInstagramUrl::Post {
                kind: InstagramPostKind::Reel,
                shortcode: "Cop84x6u7CP".to_string(),
                selected_index: None,
            })
        );
        assert_eq!(
            parse_instagram_url("https://www.instagram.com/tv/BkfuX9UB-eK/"),
            Some(ParsedInstagramUrl::Post {
                kind: InstagramPostKind::Tv,
                shortcode: "BkfuX9UB-eK".to_string(),
                selected_index: None,
            })
        );
        assert_eq!(
            parse_instagram_url("https://instagr.am/p/aye83DjauH/"),
            Some(ParsedInstagramUrl::Post {
                kind: InstagramPostKind::Post,
                shortcode: "aye83DjauH".to_string(),
                selected_index: None,
            })
        );
        assert_eq!(
            parse_instagram_url("https://www.instagram.com/share/reel/BAabc123"),
            Some(ParsedInstagramUrl::ShareLink)
        );
        assert_eq!(
            parse_instagram_url("https://www.instagram.com/stories/fruits_zipper/3570766765028588805/"),
            Some(ParsedInstagramUrl::Story {
                username: "fruits_zipper".to_string(),
                story_id: Some("3570766765028588805".to_string()),
            })
        );
        assert_eq!(
            parse_instagram_url("https://www.instagram.com/reels/audio/12345/"),
            None
        );
        assert_eq!(
            parse_instagram_url("https://instagram.com.evil.example/reel/DgiJcKLxz3a/"),
            None
        );
    }

    #[test]
    fn converts_shortcode_and_pk_roundtrip() {
        assert_eq!(shortcode_to_pk("DgiJcKLxz3a"), Some(4044836932831100378));
        assert_eq!(
            pk_to_shortcode("4044836932831100378_1543523847").as_deref(),
            Some("DgiJcKLxz3a")
        );
        assert_eq!(shortcode_to_pk("DdWYGcgzWjW"), Some(3987480516131383510));
        assert_eq!(
            pk_to_shortcode("3987480516131383510").as_deref(),
            Some("DdWYGcgzWjW")
        );
        // Long private shortcode strips the 28-char suffix.
        let private_code = format!("DdWYGcgzWjW{}", "A".repeat(28));
        assert_eq!(shortcode_to_pk(&private_code), Some(3987480516131383510));
    }

    #[tokio::test]
    #[ignore = "requires live Instagram network access"]
    async fn resolves_reported_reel_live() {
        let proxy = std::env::var("HTTPS_PROXY")
            .or_else(|_| std::env::var("https_proxy"))
            .or_else(|_| std::env::var("ALL_PROXY"))
            .unwrap_or_default();
        let ctx = ExtractContext {
            proxy,
            ..Default::default()
        };
        let col = InstagramExtractor
            .extract(
                "https://www.instagram.com/reel/DgiJcKLxz3a/?gwpx=MWMxNnp0bnFvcTh0Yg==",
                &ctx,
            )
            .await
            .expect("live Instagram reel extraction should succeed");
        assert_eq!(col.platform, "instagram");
        assert_eq!(col.id, "DgiJcKLxz3a");
        assert!(!col.items.is_empty());
        assert_eq!(col.items[0].kind, MediaKind::Video);
        assert!(!col.items[0].streams.is_empty());
        println!(
            "LIVE IG OK: author={:?} title={} streams={} first_url={}",
            col.author,
            col.title,
            col.items[0].streams.len(),
            &col.items[0].streams[0].url[..80.min(col.items[0].streams[0].url.len())]
        );
    }

    #[test]
    fn extracts_lsd_token_from_eqmc_and_array() {
        let html_eqmc = r#"<script id="__eqmc" type="application/json">{"l":"TokenEqmc123"}</script>"#;
        assert_eq!(extract_lsd_token(html_eqmc).as_deref(), Some("TokenEqmc123"));

        let html_arr = r#"["LSD",[],{"token":"TokenArr456"}]"#;
        assert_eq!(extract_lsd_token(html_arr).as_deref(), Some("TokenArr456"));
    }

    #[test]
    fn parses_reel_product_preferring_progressive_mp4_over_vp9_dash() {
        let dash = r#"<?xml version="1.0" encoding="UTF-8"?>
<MPD>
  <Period>
    <AdaptationSet contentType="video">
      <Representation id="1080v" width="1080" height="1920" bandwidth="1312984" codecs="vp09.00.40" FBQualityLabel="1080p">
        <BaseURL>https://cdn.example.com/vp9.mp4?a=1&amp;b=2</BaseURL>
      </Representation>
    </AdaptationSet>
    <AdaptationSet contentType="audio">
      <Representation id="aud" bandwidth="73392" codecs="mp4a.40.5">
        <BaseURL>https://cdn.example.com/audio.mp4?a=1&amp;b=2</BaseURL>
      </Representation>
    </AdaptationSet>
  </Period>
</MPD>"#;
        let product = serde_json::json!({
            "pk": "4044836932831100378",
            "code": "DgiJcKLxz3a",
            "user": { "username": "thatdanielwu" },
            "caption": { "text": "Early start to the day!\nSecond line" },
            "has_audio": true,
            "video_versions": [
                { "type": 101, "url": "https://cdn.example.com/prog.mp4" },
                { "type": 102, "url": "https://cdn.example.com/prog.mp4" }
            ],
            "video_dash_manifest": dash,
            "image_versions2": {
                "candidates": [
                    { "url": "https://cdn.example.com/thumb_small.jpg", "width": 320, "height": 569 },
                    { "url": "https://cdn.example.com/thumb_hd.jpg", "width": 1080, "height": 1920 }
                ]
            }
        });

        let col = parse_product_info(
            &product,
            "DgiJcKLxz3a",
            "https://www.instagram.com/reel/DgiJcKLxz3a/",
            None,
        )
        .unwrap();
        assert_eq!(col.platform, "instagram");
        assert_eq!(col.author.as_deref(), Some("thatdanielwu"));
        assert_eq!(col.title, "Early start to the day!");
        assert_eq!(col.thumbnail.as_deref(), Some("https://cdn.example.com/thumb_hd.jpg"));
        assert_eq!(col.items.len(), 1);
        assert_eq!(col.items[0].kind, MediaKind::Video);
        assert_eq!(col.items[0].streams.len(), 1);
        assert_eq!(col.items[0].streams[0].url, "https://cdn.example.com/prog.mp4");
        assert_eq!(col.items[0].streams[0].audio_url, None);
    }

    #[test]
    fn parses_carousel_with_mixed_image_and_video_and_img_index() {
        let product = serde_json::json!({
            "pk": "1455920561485265648",
            "code": "BQ0eAlwhDrw",
            "user": { "username": "instagram" },
            "carousel_media": [
                {
                    "pk": "1",
                    "image_versions2": {
                        "candidates": [
                            { "url": "https://cdn.example.com/small.jpg", "width": 320, "height": 320 },
                            { "url": "https://cdn.example.com/large.jpg", "width": 1080, "height": 1080 }
                        ]
                    }
                },
                {
                    "pk": "2",
                    "video_versions": [
                        { "type": 101, "url": "https://cdn.example.com/clip.mp4", "width": 720, "height": 1280 }
                    ],
                    "image_versions2": {
                        "candidates": [
                            { "url": "https://cdn.example.com/poster.jpg", "width": 720, "height": 1280 }
                        ]
                    }
                }
            ]
        });

        let col = parse_product_info(
            &product,
            "BQ0eAlwhDrw",
            "https://www.instagram.com/p/BQ0eAlwhDrw/?img_index=2",
            Some(2),
        )
        .unwrap();
        assert_eq!(col.current_index, Some(2));
        assert_eq!(col.items.len(), 2);
        assert_eq!(col.items[0].kind, MediaKind::Image);
        assert_eq!(col.items[0].streams[0].url, "https://cdn.example.com/large.jpg");
        assert_eq!(col.items[1].kind, MediaKind::Video);
        assert_eq!(col.items[1].streams[0].url, "https://cdn.example.com/clip.mp4");
    }

    #[test]
    fn recognizes_audience_restriction_ruling_with_typographic_apostrophe() {
        assert!(is_audience_or_login_ruling(
            "This content isn\u{2019}t available to everyone: It can't be seen by certain audiences."
        ));
        assert!(is_audience_or_login_ruling("Restricted Video"));
        assert!(!is_audience_or_login_ruling("This post was deleted"));
    }
}
