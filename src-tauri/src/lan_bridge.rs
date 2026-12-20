use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use qrcode::render::svg;
use qrcode::QrCode;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

const DEFAULT_SHARE_TTL_SECS: u64 = 300;
const ACCEPT_POLL_INTERVAL: Duration = Duration::from_millis(80);
const READ_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanFileShareInfo {
    pub share_id: String,
    pub filename: String,
    pub size_bytes: u64,
    pub host: String,
    pub port: u16,
    pub direct_url: String,
    pub app_uri: String,
    pub qr_svg: String,
    pub expires_at: u64,
    pub download_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanRemotePushInfo {
    pub session_id: String,
    pub host: String,
    pub port: u16,
    pub token: String,
    pub pair_uri: String,
    pub qr_svg: String,
    pub expires_at: u64,
    pub received_count: u32,
}

#[derive(Debug, Deserialize)]
struct RemotePushPayload {
    url: String,
    #[serde(default)]
    mode: Option<String>,
}

struct ActiveShare {
    stop_flag: Arc<AtomicBool>,
    info: LanFileShareInfo,
    downloads: Arc<AtomicU32>,
}

struct ActiveRemoteReceiver {
    stop_flag: Arc<AtomicBool>,
    info: LanRemotePushInfo,
    received: Arc<AtomicU32>,
}

pub struct LanBridgeState {
    file_share: Mutex<Option<ActiveShare>>,
    remote_receiver: Mutex<Option<ActiveRemoteReceiver>>,
}

impl Default for LanBridgeState {
    fn default() -> Self {
        Self::new()
    }
}

impl LanBridgeState {
    pub fn new() -> Self {
        Self {
            file_share: Mutex::new(None),
            remote_receiver: Mutex::new(None),
        }
    }

    pub fn stop_all(&self) {
        self.stop_file_share();
        self.stop_remote_push();
    }

    pub fn stop_file_share(&self) {
        if let Ok(mut guard) = self.file_share.lock() {
            if let Some(active) = guard.take() {
                active.stop_flag.store(true, Ordering::SeqCst);
            }
        }
    }

    pub fn stop_remote_push(&self) {
        if let Ok(mut guard) = self.remote_receiver.lock() {
            if let Some(active) = guard.take() {
                active.stop_flag.store(true, Ordering::SeqCst);
            }
        }
    }

    pub fn start_file_share(
        &self,
        filepath: &str,
        preferred_host: Option<String>,
    ) -> Result<LanFileShareInfo, String> {
        self.stop_file_share();

        let path = PathBuf::from(filepath.trim());
        if !path.is_file() {
            return Err("要分享的本地文件不存在".to_string());
        }
        let metadata = std::fs::metadata(&path)
            .map_err(|e| format!("无法读取文件信息: {e}"))?;
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("media.bin")
            .to_string();
        let size_bytes = metadata.len();

        let host = preferred_host
            .map(|h| h.trim().to_string())
            .filter(|h| !h.is_empty())
            .or_else(detect_lan_ip)
            .ok_or_else(|| "未检测到可用的局域网 IP 地址，请确认电脑已连接 Wi-Fi 或局域网".to_string())?;

        let listener = TcpListener::bind(("0.0.0.0", 0))
            .map_err(|e| format!("无法启动局域网文件分享服务: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("设置非阻塞监听失败: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("获取监听端口失败: {e}"))?
            .port();

        let token = random_token(24);
        let share_id = uuid::Uuid::new_v4().to_string();
        let now = unix_secs();
        let expires_at = now + DEFAULT_SHARE_TTL_SECS;

        let direct_url = format!("http://{host}:{port}/download/{token}");
        let encoded_name = url::form_urlencoded::byte_serialize(filename.as_bytes()).collect::<String>();
        let app_uri = format!(
            "superdownloader://pull-file?host={host}&port={port}&token={token}&name={encoded_name}"
        );
        let qr_svg = render_qr_svg(&direct_url)?;

        let info = LanFileShareInfo {
            share_id,
            filename: filename.clone(),
            size_bytes,
            host,
            port,
            direct_url,
            app_uri,
            qr_svg,
            expires_at,
            download_count: 0,
        };

        let stop_flag = Arc::new(AtomicBool::new(false));
        let downloads = Arc::new(AtomicU32::new(0));
        let thread_stop = stop_flag.clone();
        let thread_downloads = downloads.clone();

        std::thread::spawn(move || {
            run_file_share_loop(
                listener,
                path,
                filename,
                token,
                expires_at,
                thread_stop,
                thread_downloads,
            );
        });

        let mut guard = self.file_share.lock().map_err(|_| "状态锁定失败".to_string())?;
        *guard = Some(ActiveShare {
            stop_flag,
            info: info.clone(),
            downloads,
        });
        Ok(info)
    }

    pub fn get_file_share_status(&self) -> Option<LanFileShareInfo> {
        let guard = self.file_share.lock().ok()?;
        let active = guard.as_ref()?;
        let mut info = active.info.clone();
        info.download_count = active.downloads.load(Ordering::Relaxed);
        Some(info)
    }

    pub fn start_remote_push(
        &self,
        app: AppHandle,
        preferred_host: Option<String>,
    ) -> Result<LanRemotePushInfo, String> {
        self.stop_remote_push();

        let host = preferred_host
            .map(|h| h.trim().to_string())
            .filter(|h| !h.is_empty())
            .or_else(detect_lan_ip)
            .ok_or_else(|| "未检测到可用的局域网 IP 地址".to_string())?;

        let listener = TcpListener::bind(("0.0.0.0", 0))
            .map_err(|e| format!("无法启动局域网远程接收服务: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("设置非阻塞监听失败: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("获取监听端口失败: {e}"))?
            .port();

        let token = random_token(24);
        let session_id = uuid::Uuid::new_v4().to_string();
        let expires_at = unix_secs() + 1800; // 30 minutes
        let pair_uri = format!(
            "superdownloader://remote-push?host={host}&port={port}&token={token}"
        );
        let qr_svg = render_qr_svg(&pair_uri)?;

        let info = LanRemotePushInfo {
            session_id,
            host,
            port,
            token: token.clone(),
            pair_uri,
            qr_svg,
            expires_at,
            received_count: 0,
        };

        let stop_flag = Arc::new(AtomicBool::new(false));
        let received = Arc::new(AtomicU32::new(0));
        let thread_stop = stop_flag.clone();
        let thread_received = received.clone();

        std::thread::spawn(move || {
            run_remote_push_loop(
                listener,
                app,
                token,
                expires_at,
                thread_stop,
                thread_received,
            );
        });

        let mut guard = self
            .remote_receiver
            .lock()
            .map_err(|_| "状态锁定失败".to_string())?;
        *guard = Some(ActiveRemoteReceiver {
            stop_flag,
            info: info.clone(),
            received,
        });
        Ok(info)
    }

    pub fn get_remote_push_status(&self) -> Option<LanRemotePushInfo> {
        let guard = self.remote_receiver.lock().ok()?;
        let active = guard.as_ref()?;
        let mut info = active.info.clone();
        info.received_count = active.received.load(Ordering::Relaxed);
        Some(info)
    }
}

fn run_file_share_loop(
    listener: TcpListener,
    filepath: PathBuf,
    filename: String,
    token: String,
    expires_at: u64,
    stop: Arc<AtomicBool>,
    downloads: Arc<AtomicU32>,
) {
    while !stop.load(Ordering::SeqCst) && unix_secs() < expires_at {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
                handle_file_share_conn(&mut stream, &filepath, &filename, &token, &downloads);
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(ACCEPT_POLL_INTERVAL);
            }
            Err(_) => break,
        }
    }
}

fn handle_file_share_conn(
    stream: &mut TcpStream,
    filepath: &Path,
    filename: &str,
    expected_token: &str,
    downloads: &Arc<AtomicU32>,
) {
    let mut buf = [0u8; 4096];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let req_text = String::from_utf8_lossy(&buf[..n]);
    let first_line = req_text.lines().next().unwrap_or("");
    let parts: Vec<&str> = first_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let path = parts[1];
    let expected_download = format!("/download/{expected_token}");
    if path != expected_download {
        let _ = write_http_response(stream, "404 Not Found", "text/plain; charset=utf-8", b"Not found");
        return;
    }

    let Ok(mut file) = File::open(filepath) else {
        let _ = write_http_response(stream, "404 Not Found", "text/plain; charset=utf-8", b"File gone");
        return;
    };
    let size = file.metadata().map(|m| m.len()).unwrap_or(0);
    let content_type = guess_mime_type(filepath);
    let safe_name = filename.replace('"', "_");
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {size}\r\nContent-Disposition: attachment; filename=\"{safe_name}\"\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
    );
    if stream.write_all(header.as_bytes()).is_err() {
        return;
    }
    let mut chunk = [0u8; 65536];
    loop {
        match file.read(&mut chunk) {
            Ok(0) => break,
            Ok(read_bytes) => {
                if stream.write_all(&chunk[..read_bytes]).is_err() {
                    return;
                }
            }
            Err(_) => return,
        }
    }
    let _ = stream.flush();
    downloads.fetch_add(1, Ordering::Relaxed);
}

fn run_remote_push_loop(
    listener: TcpListener,
    app: AppHandle,
    token: String,
    expires_at: u64,
    stop: Arc<AtomicBool>,
    received: Arc<AtomicU32>,
) {
    while !stop.load(Ordering::SeqCst) && unix_secs() < expires_at {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
                handle_remote_push_conn(&mut stream, &app, &token, &received);
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(ACCEPT_POLL_INTERVAL);
            }
            Err(_) => break,
        }
    }
}

fn handle_remote_push_conn(
    stream: &mut TcpStream,
    app: &AppHandle,
    expected_token: &str,
    received: &Arc<AtomicU32>,
) {
    let mut buf = vec![0u8; 16384];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let req_str = String::from_utf8_lossy(&buf[..n]);
    let Some((head, body)) = req_str.split_once("\r\n\r\n") else {
        let _ = write_http_response(stream, "400 Bad Request", "application/json", b"{\"ok\":false}");
        return;
    };
    let mut lines = head.lines();
    let req_line = lines.next().unwrap_or("");
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let (method, path) = (parts[0], parts[1]);

    let auth_ok = lines.any(|line| {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("authorization") {
                return v.trim() == format!("Bearer {expected_token}");
            }
        }
        false
    });
    if !auth_ok {
        let _ = write_http_response(
            stream,
            "401 Unauthorized",
            "application/json",
            b"{\"ok\":false,\"error\":\"unauthorized\"}",
        );
        return;
    }

    if method == "GET" && path == "/ping" {
        let _ = write_http_response(stream, "200 OK", "application/json", b"{\"ok\":true,\"service\":\"super-downloader\"}");
        return;
    }

    if method == "POST" && path == "/push" {
        let Ok(payload) = serde_json::from_str::<RemotePushPayload>(body.trim()) else {
            let _ = write_http_response(
                stream,
                "400 Bad Request",
                "application/json",
                b"{\"ok\":false,\"error\":\"invalid json\"}",
            );
            return;
        };
        let url = payload.url.trim().to_string();
        if !url.starts_with("http://") && !url.starts_with("https://") && !url.starts_with("magnet:") {
            let _ = write_http_response(
                stream,
                "400 Bad Request",
                "application/json",
                b"{\"ok\":false,\"error\":\"unsupported url\"}",
            );
            return;
        }
        let app_clone = app.clone();
        let mode = payload.mode.unwrap_or_else(|| "media".to_string());
        tauri::async_runtime::spawn(async move {
            let config = crate::config::AppConfig::load();
            let manager = app_clone.state::<crate::downloader::DownloadManager>();
            if url.starts_with("magnet:") || mode == "torrent" {
                let _ = manager
                    .start_torrent_download(&app_clone, &url, &config.download_path, &config.proxy)
                    .await;
            } else if mode == "file" {
                let proxy = config.resolve_proxy_for_url(&url);
                let _ = manager
                    .start_file_download(
                        &app_clone,
                        &url,
                        None,
                        &config.download_path,
                        &proxy,
                        config.max_concurrent,
                        config.file_download_concurrency,
                        config.speed_limit_kbps,
                    )
                    .await;
            } else {
                let selected_browser = (!config.preferred_browser.is_empty())
                    .then_some(config.preferred_browser.clone());
                let browser_cookie_file = crate::browser_cookies::existing_cookie_file_for_browser(
                    &url,
                    selected_browser.as_deref(),
                )
                .map(|path| path.to_string_lossy().to_string());
                let fallback_browser = if browser_cookie_file.is_some() {
                    None
                } else {
                    selected_browser
                };
                let _ = manager
                    .start_download(
                        &app_clone,
                        &url,
                        None,
                        None,
                        None,
                        fallback_browser,
                        browser_cookie_file,
                        &config.default_format,
                        false,
                        crate::downloader::MediaDownloadOptions::default(),
                        &config,
                    )
                    .await;
            }
        });
        received.fetch_add(1, Ordering::Relaxed);
        let _ = write_http_response(stream, "200 OK", "application/json", b"{\"ok\":true}");
        return;
    }

    let _ = write_http_response(stream, "404 Not Found", "application/json", b"{\"ok\":false}");
}

fn write_http_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn guess_mime_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "flac" => "audio/flac",
        _ => "application/octet-stream",
    }
}

fn detect_lan_ip() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(v4) if !v4.is_loopback() && v4 != Ipv4Addr::UNSPECIFIED => Some(v4.to_string()),
        _ => None,
    }
}

fn random_token(byte_len: usize) -> String {
    let mut bytes = Vec::with_capacity(byte_len);
    while bytes.len() < byte_len {
        bytes.extend_from_slice(uuid::Uuid::new_v4().as_bytes());
    }
    bytes.truncate(byte_len);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn render_qr_svg(content: &str) -> Result<String, String> {
    let code = QrCode::new(content.as_bytes()).map_err(|e| format!("生成二维码失败: {e}"))?;
    Ok(code
        .render::<svg::Color>()
        .min_dimensions(200, 200)
        .dark_color(svg::Color("#1c1917"))
        .light_color(svg::Color("#ffffff"))
        .build())
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_local_file_over_loopback_and_tracks_download_count() {
        let dir = std::env::temp_dir().join(format!("sd-lan-share-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("clip.mp4");
        std::fs::write(&file, b"hello-lan-video-bytes").unwrap();

        let state = LanBridgeState::new();
        let info = state
            .start_file_share(file.to_str().unwrap(), Some("127.0.0.1".to_string()))
            .unwrap();
        assert!(info.qr_svg.contains("<svg"));
        assert!(info.direct_url.starts_with("http://127.0.0.1:"));

        let mut client = TcpStream::connect(format!("127.0.0.1:{}", info.port)).unwrap();
        let path = info.direct_url.split(&format!(":{}", info.port)).nth(1).unwrap();
        let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        client.write_all(req.as_bytes()).unwrap();
        let mut resp = Vec::new();
        client.read_to_end(&mut resp).unwrap();
        let resp_str = String::from_utf8_lossy(&resp);
        assert!(resp_str.contains("200 OK"));
        assert!(resp_str.ends_with("hello-lan-video-bytes"));

        std::thread::sleep(Duration::from_millis(50));
        let status = state.get_file_share_status().unwrap();
        assert_eq!(status.download_count, 1);

        state.stop_all();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
