use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager};

const POLL_INTERVAL: Duration = Duration::from_millis(80);
const READ_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalApiStatus {
    pub running: bool,
    pub port: u16,
    pub requires_token: bool,
}

#[derive(Debug, Deserialize)]
struct ApiDownloadRequest {
    url: String,
    #[serde(default)]
    mode: Option<String>,
}

struct ActiveApiServer {
    stop_flag: Arc<AtomicBool>,
    port: u16,
    requires_token: bool,
}

pub struct LocalApiState {
    active: Mutex<Option<ActiveApiServer>>,
}

impl Default for LocalApiState {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalApiState {
    pub fn new() -> Self {
        Self {
            active: Mutex::new(None),
        }
    }

    pub fn stop(&self) {
        if let Ok(mut guard) = self.active.lock() {
            if let Some(srv) = guard.take() {
                srv.stop_flag.store(true, Ordering::SeqCst);
            }
        }
    }

    pub fn status(&self) -> LocalApiStatus {
        if let Ok(guard) = self.active.lock() {
            if let Some(srv) = guard.as_ref() {
                return LocalApiStatus {
                    running: true,
                    port: srv.port,
                    requires_token: srv.requires_token,
                };
            }
        }
        let cfg = crate::config::AppConfig::load();
        LocalApiStatus {
            running: false,
            port: cfg.local_api_port,
            requires_token: !cfg.local_api_token.trim().is_empty(),
        }
    }

    pub fn sync_with_config(&self, app: AppHandle, config: &crate::config::AppConfig) -> Result<LocalApiStatus, String> {
        self.stop();
        if !config.local_api_enabled {
            return Ok(self.status());
        }
        let port = config.local_api_port.max(1024);
        let token = config.local_api_token.trim().to_string();
        let listener = TcpListener::bind(("127.0.0.1", port))
            .map_err(|e| format!("无法在 127.0.0.1:{port} 启动本地 HTTP API: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("设置本地 API 非阻塞失败: {e}"))?;

        let stop_flag = Arc::new(AtomicBool::new(false));
        let thread_stop = stop_flag.clone();
        let requires_token = !token.is_empty();

        std::thread::spawn(move || {
            while !thread_stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
                        handle_api_conn(&mut stream, &app, &token);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(POLL_INTERVAL);
                    }
                    Err(_) => break,
                }
            }
        });

        let mut guard = self.active.lock().map_err(|_| "API 状态锁定失败".to_string())?;
        *guard = Some(ActiveApiServer {
            stop_flag,
            port,
            requires_token,
        });
        Ok(LocalApiStatus {
            running: true,
            port,
            requires_token,
        })
    }
}

fn handle_api_conn(stream: &mut TcpStream, app: &AppHandle, expected_token: &str) {
    let mut buf = vec![0u8; 16384];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let req_str = String::from_utf8_lossy(&buf[..n]);
    let (head, body) = req_str.split_once("\r\n\r\n").unwrap_or((&req_str, ""));
    let mut lines = head.lines();
    let req_line = lines.next().unwrap_or("");
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let (method, path) = (parts[0], parts[1]);

    if method == "GET" && path == "/api/health" {
        let _ = write_json(stream, "200 OK", b"{\"ok\":true,\"app\":\"SuperDownloader\"}");
        return;
    }

    if !expected_token.is_empty() {
        let auth_ok = lines.any(|line| {
            if let Some((k, v)) = line.split_once(':') {
                if k.trim().eq_ignore_ascii_case("authorization") {
                    return v.trim() == format!("Bearer {expected_token}");
                }
            }
            false
        });
        if !auth_ok {
            let _ = write_json(stream, "401 Unauthorized", b"{\"ok\":false,\"error\":\"unauthorized\"}");
            return;
        }
    }

    if method == "POST" && path == "/api/download" {
        let Ok(payload) = serde_json::from_str::<ApiDownloadRequest>(body.trim()) else {
            let _ = write_json(stream, "400 Bad Request", b"{\"ok\":false,\"error\":\"invalid json\"}");
            return;
        };
        let url = payload.url.trim().to_string();
        if !url.starts_with("http://") && !url.starts_with("https://") && !url.starts_with("magnet:") {
            let _ = write_json(stream, "400 Bad Request", b"{\"ok\":false,\"error\":\"unsupported url\"}");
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
        let _ = write_json(stream, "200 OK", b"{\"ok\":true,\"queued\":true}");
        return;
    }

    let _ = write_json(stream, "404 Not Found", b"{\"ok\":false,\"error\":\"not found\"}");
}

fn write_json(stream: &mut TcpStream, status: &str, body: &[u8]) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

pub async fn fire_webhook(webhook_url: &str, event: &str, title: &str, url: &str, filepath: Option<&str>) {
    let target = webhook_url.trim();
    if target.is_empty() || (!target.starts_with("http://") && !target.starts_with("https://")) {
        return;
    }
    let client = reqwest::Client::new();
    let payload = serde_json::json!({
        "event": event,
        "title": title,
        "url": url,
        "filepath": filepath,
    });
    let _ = client
        .post(target)
        .header("Content-Type", "application/json")
        .body(payload.to_string())
        .send()
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_default_stopped_status() {
        let state = LocalApiState::new();
        assert!(!state.status().running);
    }
}
