use crate::browser_cookies::{cookie_file_path_for_site, cookie_text_is_usable_now, CookieSite};
use aes_gcm::aead::{Aead, KeyInit, OsRng};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use qrcode::render::svg;
use qrcode::QrCode;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

pub const MOBILE_COOKIE_SYNC_EVENT: &str = "mobile-cookie-sync-status";
const SESSION_TTL_SECS: u64 = 180;
const SOCKET_READ_TIMEOUT: Duration = Duration::from_secs(5);
const ACCEPT_POLL_INTERVAL: Duration = Duration::from_millis(80);
const MAX_HTTP_REQUEST_BYTES: usize = 8192;

#[derive(Debug, Clone, Copy)]
struct MobileSiteDef {
    platform: &'static str,
    display_name: &'static str,
    cookie_site: CookieSite,
    login_url: &'static str,
}

const MOBILE_SITES: &[MobileSiteDef] = &[
    MobileSiteDef {
        platform: "bilibili",
        display_name: "B站",
        cookie_site: CookieSite::Bilibili,
        login_url: "https://passport.bilibili.com/login",
    },
    MobileSiteDef {
        platform: "youtube",
        display_name: "YouTube",
        cookie_site: CookieSite::YouTube,
        login_url: "https://www.youtube.com/",
    },
    MobileSiteDef {
        platform: "douyin",
        display_name: "抖音",
        cookie_site: CookieSite::Douyin,
        login_url: "https://www.douyin.com/",
    },
    MobileSiteDef {
        platform: "xiaohongshu",
        display_name: "小红书",
        cookie_site: CookieSite::Xiaohongshu,
        login_url: "https://www.xiaohongshu.com/",
    },
    MobileSiteDef {
        platform: "twitter",
        display_name: "X (Twitter)",
        cookie_site: CookieSite::Twitter,
        login_url: "https://x.com/i/flow/login",
    },
    MobileSiteDef {
        platform: "instagram",
        display_name: "Instagram",
        cookie_site: CookieSite::Instagram,
        login_url: "https://www.instagram.com/accounts/login/",
    },
    MobileSiteDef {
        platform: "threads",
        display_name: "Threads",
        cookie_site: CookieSite::Threads,
        login_url: "https://www.threads.net/login",
    },
    MobileSiteDef {
        platform: "weibo",
        display_name: "微博",
        cookie_site: CookieSite::Weibo,
        login_url: "https://weibo.com/newlogin",
    },
    MobileSiteDef {
        platform: "tiktok",
        display_name: "TikTok",
        cookie_site: CookieSite::TikTok,
        login_url: "https://www.tiktok.com/login",
    },
    MobileSiteDef {
        platform: "kuaishou",
        display_name: "快手",
        cookie_site: CookieSite::Kuaishou,
        login_url: "https://www.kuaishou.com/",
    },
    MobileSiteDef {
        platform: "pinterest",
        display_name: "Pinterest",
        cookie_site: CookieSite::Pinterest,
        login_url: "https://www.pinterest.com/login/",
    },
    MobileSiteDef {
        platform: "reddit",
        display_name: "Reddit",
        cookie_site: CookieSite::Reddit,
        login_url: "https://www.reddit.com/login/",
    },
];

pub fn login_url_for_platform(platform: &str) -> Option<&'static str> {
    let key = platform.trim().to_ascii_lowercase();
    MOBILE_SITES
        .iter()
        .find(|def| def.platform == key)
        .map(|def| def.login_url)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MobileSyncSiteStatus {
    pub platform: String,
    pub display_name: String,
    pub login_url: String,
    pub ready: bool,
    pub cookie_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MobileSyncOverview {
    pub sites: Vec<MobileSyncSiteStatus>,
    pub lan_ips: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncCookieEntry {
    pub domain: String,
    pub path: String,
    pub name: String,
    pub value: String,
    pub secure: bool,
    pub http_only: bool,
    pub expires: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncSitePayload {
    pub platform: String,
    pub display_name: String,
    pub cookies: Vec<SyncCookieEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MobileCookieSyncBundle {
    pub version: u32,
    pub created_at: u64,
    pub sites: Vec<SyncSitePayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EncryptedSyncEnvelope {
    version: u32,
    nonce: String,
    ciphertext: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileSyncSessionInfo {
    pub session_id: String,
    pub host: String,
    pub port: u16,
    pub available_hosts: Vec<String>,
    pub sync_url: String,
    pub qr_svg: String,
    pub platforms: Vec<String>,
    pub cookie_count: usize,
    pub expires_at: u64,
    pub ttl_seconds: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileSyncStatusEvent {
    pub session_id: String,
    pub status: String,
    pub platforms: Vec<String>,
    pub cookie_count: usize,
}

struct ActiveSession {
    session_id: String,
    port: u16,
    token: String,
    key_b64: String,
    available_hosts: Vec<String>,
    platforms: Vec<String>,
    cookie_count: usize,
    expires_at: u64,
    stop: Arc<AtomicBool>,
}

pub struct MobileSyncState {
    active: Mutex<Option<ActiveSession>>,
}

impl Default for MobileSyncState {
    fn default() -> Self {
        Self::new()
    }
}

impl MobileSyncState {
    pub fn new() -> Self {
        Self {
            active: Mutex::new(None),
        }
    }

    pub fn stop(&self) {
        if let Ok(mut guard) = self.active.lock() {
            if let Some(session) = guard.take() {
                session.stop.store(true, Ordering::SeqCst);
            }
        }
    }

    pub fn switch_host(&self, host: &str) -> Result<MobileSyncSessionInfo, String> {
        let trimmed = host.trim();
        let ip: Ipv4Addr = trimmed
            .parse()
            .map_err(|_| "请输入有效的局域网 IPv4 地址".to_string())?;
        if ip.is_loopback() || ip.is_unspecified() {
            return Err("请选择有效的局域网 IPv4 地址，手机无法访问 127.0.0.1".to_string());
        }

        let guard = self.active.lock().map_err(|_| "同步状态锁异常".to_string())?;
        let Some(session) = guard.as_ref() else {
            return Err("当前没有正在进行的同步会话".to_string());
        };
        let now = unix_now_secs();
        if now >= session.expires_at {
            return Err("当前同步二维码已过期，请重新生成".to_string());
        }

        let sync_url = build_sync_uri(&ip.to_string(), session.port, &session.token, &session.key_b64);
        let qr_svg = render_qr_svg(&sync_url)?;
        Ok(MobileSyncSessionInfo {
            session_id: session.session_id.clone(),
            host: ip.to_string(),
            port: session.port,
            available_hosts: session.available_hosts.clone(),
            sync_url,
            qr_svg,
            platforms: session.platforms.clone(),
            cookie_count: session.cookie_count,
            expires_at: session.expires_at,
            ttl_seconds: session.expires_at.saturating_sub(now),
        })
    }

    pub fn start(
        &self,
        app: AppHandle,
        requested_platforms: Option<Vec<String>>,
        preferred_host: Option<String>,
    ) -> Result<MobileSyncSessionInfo, String> {
        self.stop();

        let sites = collect_sync_payloads(requested_platforms.as_deref())?;
        if sites.is_empty() {
            return Err(
                "未检测到可同步的桌面端登录会话。请先连接浏览器扩展，并在浏览器中登录对应平台后点击刷新重试。"
                    .to_string(),
            );
        }

        let available_hosts = discover_lan_ipv4_addresses();
        let selected_host = preferred_host
            .as_deref()
            .map(str::trim)
            .filter(|h| h.parse::<Ipv4Addr>().is_ok_and(|ip| !ip.is_loopback() && !ip.is_unspecified()))
            .map(str::to_string)
            .or_else(|| available_hosts.first().cloned())
            .ok_or_else(|| {
                "未能识别本机局域网 IP，请确认电脑已连接 Wi-Fi 或局域网后重试。".to_string()
            })?;

        let now = unix_now_secs();
        let expires_at = now + SESSION_TTL_SECS;
        let cookie_count: usize = sites.iter().map(|s| s.cookies.len()).sum();
        let platforms: Vec<String> = sites.iter().map(|s| s.platform.clone()).collect();
        let bundle = MobileCookieSyncBundle {
            version: 1,
            created_at: now,
            sites,
        };
        let plaintext = serde_json::to_vec(&bundle)
            .map_err(|e| format!("序列化 Cookie 数据失败: {e}"))?;

        let mut token_bytes = [0u8; 18];
        let mut key_bytes = [0u8; 32];
        fill_random_bytes(&mut token_bytes);
        fill_random_bytes(&mut key_bytes);
        let token = URL_SAFE_NO_PAD.encode(token_bytes);
        let key_b64 = URL_SAFE_NO_PAD.encode(key_bytes);
        let session_id = uuid::Uuid::new_v4().to_string();

        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0))
            .map_err(|e| format!("启动局域网同步服务失败: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("读取本地监听端口失败: {e}"))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("配置同步监听套接字失败: {e}"))?;

        let sync_url = build_sync_uri(&selected_host, port, &token, &key_b64);
        let qr_svg = render_qr_svg(&sync_url)?;
        let stop = Arc::new(AtomicBool::new(false));

        let info = MobileSyncSessionInfo {
            session_id: session_id.clone(),
            host: selected_host,
            port,
            available_hosts: available_hosts.clone(),
            sync_url,
            qr_svg,
            platforms: platforms.clone(),
            cookie_count,
            expires_at,
            ttl_seconds: SESSION_TTL_SECS,
        };

        {
            let mut guard = self.active.lock().map_err(|_| "同步状态锁异常".to_string())?;
            *guard = Some(ActiveSession {
                session_id: session_id.clone(),
                port,
                token: token.clone(),
                key_b64,
                available_hosts,
                platforms: platforms.clone(),
                cookie_count,
                expires_at,
                stop: stop.clone(),
            });
        }

        let thread_stop = stop.clone();
        std::thread::Builder::new()
            .name("mobile-cookie-sync".to_string())
            .spawn(move || {
                run_sync_server(
                    listener,
                    app,
                    session_id,
                    token,
                    key_bytes,
                    plaintext,
                    platforms,
                    cookie_count,
                    expires_at,
                    thread_stop,
                );
            })
            .map_err(|e| format!("启动同步后台线程失败: {e}"))?;

        Ok(info)
    }
}

pub fn get_sync_overview() -> MobileSyncOverview {
    let now = unix_now_secs();
    let sites = MOBILE_SITES
        .iter()
        .map(|def| {
            let path = cookie_file_path_for_site(def.cookie_site);
            let updated_at = fs::metadata(&path)
                .ok()
                .and_then(|meta| meta.modified().ok())
                .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs());
            match fs::read_to_string(&path) {
                Ok(content) if cookie_text_is_usable_now(def.cookie_site, &content) => {
                    let cookies = parse_site_netscape_cookies(def.cookie_site, &content, now);
                    let ready = !cookies.is_empty();
                    MobileSyncSiteStatus {
                        platform: def.platform.to_string(),
                        display_name: def.display_name.to_string(),
                        login_url: def.login_url.to_string(),
                        ready,
                        cookie_count: cookies.len(),
                        updated_at,
                    }
                }
                _ => MobileSyncSiteStatus {
                    platform: def.platform.to_string(),
                    display_name: def.display_name.to_string(),
                    login_url: def.login_url.to_string(),
                    ready: false,
                    cookie_count: 0,
                    updated_at: None,
                },
            }
        })
        .collect();

    MobileSyncOverview {
        sites,
        lan_ips: discover_lan_ipv4_addresses(),
    }
}

fn collect_sync_payloads(
    requested_platforms: Option<&[String]>,
) -> Result<Vec<SyncSitePayload>, String> {
    let now = unix_now_secs();
    let filter: Option<HashSet<String>> = requested_platforms.map(|list| {
        list.iter()
            .map(|item| item.trim().to_ascii_lowercase())
            .filter(|item| !item.is_empty())
            .collect()
    });

    let mut payloads = Vec::new();
    for def in MOBILE_SITES {
        if let Some(ref wanted) = filter {
            if !wanted.contains(def.platform) {
                continue;
            }
        }
        let path = cookie_file_path_for_site(def.cookie_site);
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        if !cookie_text_is_usable_now(def.cookie_site, &content) {
            continue;
        }
        let cookies = parse_site_netscape_cookies(def.cookie_site, &content, now);
        if !cookies.is_empty() {
            payloads.push(SyncSitePayload {
                platform: def.platform.to_string(),
                display_name: def.display_name.to_string(),
                cookies,
            });
        }
    }
    Ok(payloads)
}

fn parse_site_netscape_cookies(
    site: CookieSite,
    content: &str,
    now: u64,
) -> Vec<SyncCookieEntry> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();

    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (http_only, line) = if let Some(rest) = trimmed.strip_prefix("#HttpOnly_") {
            (true, rest)
        } else if trimmed.starts_with('#') {
            continue;
        } else {
            (false, trimmed)
        };

        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 7 {
            continue;
        }
        let domain = fields[0].trim().to_ascii_lowercase();
        let path = fields[2].trim();
        let secure = fields[3].trim().eq_ignore_ascii_case("TRUE");
        let expires = fields[4].trim().parse::<u64>().unwrap_or(0);
        let name = fields[5].trim();
        let value = fields[6].trim();

        if domain.is_empty() || name.is_empty() || value.is_empty() {
            continue;
        }
        if !site.accepts_domain(&domain) || !site.accepts_cookie(name) {
            continue;
        }
        if expires > 0 && expires <= now {
            continue;
        }

        let normalized_path = if path.is_empty() { "/" } else { path };
        let dedup_key = (domain.clone(), normalized_path.to_string(), name.to_string());
        if !seen.insert(dedup_key) {
            continue;
        }

        entries.push(SyncCookieEntry {
            domain,
            path: normalized_path.to_string(),
            name: name.to_string(),
            value: value.to_string(),
            secure,
            http_only,
            expires,
        });
    }
    entries
}

#[allow(clippy::too_many_arguments)]
fn run_sync_server(
    listener: TcpListener,
    app: AppHandle,
    session_id: String,
    token: String,
    key_bytes: [u8; 32],
    plaintext: Vec<u8>,
    platforms: Vec<String>,
    cookie_count: usize,
    expires_at: u64,
    stop: Arc<AtomicBool>,
) {
    while !stop.load(Ordering::SeqCst) {
        if unix_now_secs() >= expires_at {
            let _ = app.emit(
                MOBILE_COOKIE_SYNC_EVENT,
                MobileSyncStatusEvent {
                    session_id: session_id.clone(),
                    status: "expired".to_string(),
                    platforms: platforms.clone(),
                    cookie_count,
                },
            );
            break;
        }

        match listener.accept() {
            Ok((stream, _peer)) => {
                if handle_sync_connection(stream, &token, &key_bytes, &plaintext, expires_at) {
                    let _ = app.emit(
                        MOBILE_COOKIE_SYNC_EVENT,
                        MobileSyncStatusEvent {
                            session_id: session_id.clone(),
                            status: "completed".to_string(),
                            platforms: platforms.clone(),
                            cookie_count,
                        },
                    );
                    stop.store(true, Ordering::SeqCst);
                    break;
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(ACCEPT_POLL_INTERVAL);
            }
            Err(_) => {
                break;
            }
        }
    }
}

fn handle_sync_connection(
    mut stream: TcpStream,
    expected_token: &str,
    key_bytes: &[u8; 32],
    plaintext: &[u8],
    expires_at: u64,
) -> bool {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(SOCKET_READ_TIMEOUT));
    let _ = stream.set_write_timeout(Some(SOCKET_READ_TIMEOUT));

    let mut buf = vec![0u8; MAX_HTTP_REQUEST_BYTES];
    let n = match stream.read(&mut buf) {
        Ok(size) if size > 0 => size,
        _ => return false,
    };
    let request_text = String::from_utf8_lossy(&buf[..n]);
    let Some(first_line) = request_text.lines().next() else {
        write_http_json(&mut stream, 400, "Bad Request", r#"{"error":"Invalid request"}"#);
        return false;
    };

    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");
    if method != "GET" {
        write_http_json(
            &mut stream,
            405,
            "Method Not Allowed",
            r#"{"error":"Method not allowed"}"#,
        );
        return false;
    }

    let parsed = match url::Url::parse(&format!("http://localhost{target}")) {
        Ok(u) => u,
        Err(_) => {
            write_http_json(&mut stream, 400, "Bad Request", r#"{"error":"Invalid URL"}"#);
            return false;
        }
    };

    if parsed.path() != "/cookie-sync" {
        write_http_json(&mut stream, 404, "Not Found", r#"{"error":"Not found"}"#);
        return false;
    }

    let supplied_token = parsed
        .query_pairs()
        .find(|(k, _)| k == "t")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default();

    if !constant_time_eq(supplied_token.as_bytes(), expected_token.as_bytes()) {
        write_http_json(
            &mut stream,
            403,
            "Forbidden",
            r#"{"error":"同步凭证无效，请重新扫码"}"#,
        );
        return false;
    }

    if unix_now_secs() >= expires_at {
        write_http_json(
            &mut stream,
            410,
            "Gone",
            r#"{"error":"该二维码已过期，请在桌面端重新生成"}"#,
        );
        return false;
    }

    match encrypt_payload(key_bytes, plaintext) {
        Ok(envelope) => {
            if let Ok(body) = serde_json::to_string(&envelope) {
                write_http_json(&mut stream, 200, "OK", &body);
                return true;
            }
            write_http_json(
                &mut stream,
                500,
                "Internal Server Error",
                r#"{"error":"序列化加密数据失败"}"#,
            );
            false
        }
        Err(_) => {
            write_http_json(
                &mut stream,
                500,
                "Internal Server Error",
                r#"{"error":"加密同步数据失败"}"#,
            );
            false
        }
    }
}

fn encrypt_payload(
    key_bytes: &[u8; 32],
    plaintext: &[u8],
) -> Result<EncryptedSyncEnvelope, String> {
    let key = Key::<Aes256Gcm>::from_slice(key_bytes);
    let cipher = Aes256Gcm::new(key);
    let mut nonce_bytes = [0u8; 12];
    fill_random_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|_| "AES-GCM encrypt failed".to_string())?;
    Ok(EncryptedSyncEnvelope {
        version: 1,
        nonce: URL_SAFE_NO_PAD.encode(nonce_bytes),
        ciphertext: URL_SAFE_NO_PAD.encode(ciphertext),
    })
}

fn write_http_json(stream: &mut TcpStream, status: u16, reason: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

fn build_sync_uri(host: &str, port: u16, token: &str, key_b64: &str) -> String {
    format!("superdownloader://cookie-sync?v=1&h={host}&p={port}&t={token}&k={key_b64}")
}

fn render_qr_svg(content: &str) -> Result<String, String> {
    let code = QrCode::new(content.as_bytes()).map_err(|e| format!("生成二维码失败: {e}"))?;
    let rendered = code
        .render::<svg::Color>()
        .min_dimensions(220, 220)
        .quiet_zone(true)
        .dark_color(svg::Color("#1F1D1A"))
        .light_color(svg::Color("#FFFFFF"))
        .build();
    Ok(rendered)
}

fn fill_random_bytes(dest: &mut [u8]) {
    use aes_gcm::aead::rand_core::RngCore;
    OsRng.fill_bytes(dest);
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Discovers local LAN IPv4 addresses, prioritizing the default outbound route and private RFC1918
/// Wi-Fi/Ethernet subnets over virtual/VPN interfaces.
pub fn discover_lan_ipv4_addresses() -> Vec<String> {
    let mut candidates: Vec<Ipv4Addr> = Vec::new();

    // 1. Primary outbound interface via UDP routing-table lookup (no packets are transmitted).
    for probe in ["223.5.5.5:80", "8.8.8.8:80", "1.1.1.1:80"] {
        if let Ok(sock) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) {
            if sock.connect(probe).is_ok() {
                if let Ok(addr) = sock.local_addr() {
                    if let IpAddr::V4(ip) = addr.ip() {
                        if is_usable_lan_ipv4(ip) && !candidates.contains(&ip) {
                            candidates.push(ip);
                        }
                    }
                }
            }
        }
    }

    // 2. Enumerate additional local interfaces via OS utility so multi-NIC / VPN users can switch.
    for ip in enumerate_os_ipv4_addresses() {
        if is_usable_lan_ipv4(ip) && !candidates.contains(&ip) {
            candidates.push(ip);
        }
    }

    // Sort: keep RFC1918 192.168.x.x / 10.x.x.x / 172.16-31.x.x first, preserving primary order.
    let primary = candidates.first().copied();
    candidates.sort_by_key(|ip| {
        let is_primary = primary == Some(*ip);
        let octets = ip.octets();
        let rank = if is_primary && is_private_lan(octets) {
            0
        } else if octets[0] == 192 && octets[1] == 168 {
            1
        } else if octets[0] == 10 {
            2
        } else if octets[0] == 172 && (16..=31).contains(&octets[1]) {
            3
        } else if is_primary {
            4
        } else {
            5
        };
        (rank, octets)
    });

    candidates.into_iter().map(|ip| ip.to_string()).collect()
}

fn is_private_lan(octets: [u8; 4]) -> bool {
    (octets[0] == 192 && octets[1] == 168)
        || octets[0] == 10
        || (octets[0] == 172 && (16..=31).contains(&octets[1]))
}

fn is_usable_lan_ipv4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    if ip.is_loopback() || ip.is_unspecified() || ip.is_link_local() || ip.is_multicast() {
        return false;
    }
    // Skip CGNAT / Tailscale / Clash fake-ip (198.18.0.0/15) ranges when looking for Wi-Fi LAN IP.
    if o[0] == 198 && (o[1] == 18 || o[1] == 19) {
        return false;
    }
    true
}

fn enumerate_os_ipv4_addresses() -> Vec<Ipv4Addr> {
    let mut found = Vec::new();
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if let Ok(output) = Command::new("ipconfig")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let text = String::from_utf8_lossy(&output.stdout);
            for line in text.lines() {
                if !line.contains("IPv4") {
                    continue;
                }
                if let Some((_, rhs)) = line.rsplit_once(':') {
                    let candidate = rhs.trim().trim_end_matches("(Preferred)").trim();
                    if let Ok(ip) = candidate.parse::<Ipv4Addr>() {
                        found.push(ip);
                    }
                }
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(output) = Command::new("ifconfig").output() {
            let text = String::from_utf8_lossy(&output.stdout);
            for line in text.lines() {
                let trimmed = line.trim();
                if let Some(rest) = trimmed.strip_prefix("inet ") {
                    if let Some(token) = rest.split_whitespace().next() {
                        let clean = token.strip_prefix("addr:").unwrap_or(token);
                        if let Ok(ip) = clean.parse::<Ipv4Addr>() {
                            found.push(ip);
                        }
                    }
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypts_and_decrypts_cookie_bundle_with_aes_256_gcm() {
        let mut key_bytes = [0u8; 32];
        fill_random_bytes(&mut key_bytes);
        let bundle = MobileCookieSyncBundle {
            version: 1,
            created_at: 1_700_000_000,
            sites: vec![SyncSitePayload {
                platform: "douyin".to_string(),
                display_name: "抖音".to_string(),
                cookies: vec![SyncCookieEntry {
                    domain: ".douyin.com".to_string(),
                    path: "/".to_string(),
                    name: "sessionid".to_string(),
                    value: "secret_cookie_value".to_string(),
                    secure: true,
                    http_only: true,
                    expires: 1_900_000_000,
                }],
            }],
        };

        let raw = serde_json::to_vec(&bundle).unwrap();
        let envelope = encrypt_payload(&key_bytes, &raw).unwrap();
        assert_eq!(envelope.version, 1);

        let nonce_raw = URL_SAFE_NO_PAD.decode(&envelope.nonce).unwrap();
        assert_eq!(nonce_raw.len(), 12);
        let cipher_raw = URL_SAFE_NO_PAD.decode(&envelope.ciphertext).unwrap();

        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&key_bytes));
        let decrypted = cipher
            .decrypt(Nonce::from_slice(&nonce_raw), cipher_raw.as_ref())
            .unwrap();
        let decoded: MobileCookieSyncBundle = serde_json::from_slice(&decrypted).unwrap();
        assert_eq!(decoded, bundle);
    }

    #[test]
    fn parses_netscape_cookies_preserving_http_only_and_filtering_expired() {
        let content = "\
# Netscape HTTP Cookie File
#HttpOnly_.xiaohongshu.com\tTRUE\t/\tTRUE\t2000\tweb_session\t0400_live
.xiaohongshu.com\tTRUE\t/\tTRUE\t500\ta1\texpired_val
.xiaohongshu.com\tTRUE\t/\tTRUE\t0\twebId\tactive_web_id
.evil.com\tTRUE\t/\tTRUE\t0\tweb_session\tbad_domain
";
        let cookies = parse_site_netscape_cookies(CookieSite::Xiaohongshu, content, 1000);
        assert_eq!(cookies.len(), 2);
        assert_eq!(cookies[0].name, "web_session");
        assert!(cookies[0].http_only);
        assert!(cookies[0].secure);
        assert_eq!(cookies[1].name, "webId");
        assert!(!cookies[1].http_only);
    }

    #[test]
    fn renders_valid_qr_svg_for_sync_uri() {
        let uri = build_sync_uri("192.168.1.42", 54321, "abc123", "xyz789");
        assert_eq!(
            uri,
            "superdownloader://cookie-sync?v=1&h=192.168.1.42&p=54321&t=abc123&k=xyz789"
        );
        let svg = render_qr_svg(&uri).unwrap();
        assert!(svg.contains("<svg"));
        assert!(svg.contains("</svg>"));
    }

    #[test]
    fn constant_time_eq_checks_length_and_contents() {
        assert!(constant_time_eq(b"token123", b"token123"));
        assert!(!constant_time_eq(b"token123", b"token124"));
        assert!(!constant_time_eq(b"token123", b"token12"));
    }

    #[test]
    fn mobile_sites_cover_all_twelve_login_platforms_with_https_urls() {
        let expected = [
            "bilibili",
            "youtube",
            "douyin",
            "xiaohongshu",
            "twitter",
            "instagram",
            "threads",
            "weibo",
            "tiktok",
            "kuaishou",
            "pinterest",
            "reddit",
        ];
        assert_eq!(MOBILE_SITES.len(), expected.len());
        for key in expected {
            let url = login_url_for_platform(key).expect("platform login URL must exist");
            assert!(url.starts_with("https://"), "non-https login URL for {key}: {url}");
        }
        assert_eq!(login_url_for_platform("unknown"), None);
    }
}
