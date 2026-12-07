use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use tauri_app_lib::browser_cookies::CookieSite;
use tauri_app_lib::extension_ipc::{
    self, DirectMediaItem, ExtensionTaskSummary, FileDownloadDelivery, OpenUrlDelivery,
    QuickDownloadDelivery,
};

const EXTENSION_ID: &str = "ddbacnjabnldknjepmocklfbheeogbim";
const HOST_NAME: &str = "com.luhui.super_downloader.cookie_host";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BridgeRequest {
    kind: String,
    #[serde(default)]
    cookies: Vec<BrowserCookie>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    referer: Option<String>,
    #[serde(default)]
    filename: Option<String>,
    #[serde(default)]
    direct_media: Option<Vec<DirectMediaItem>>,
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    action: Option<String>,
    #[serde(default)]
    task_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrowserCookie {
    domain: String,
    path: String,
    name: String,
    value: String,
    secure: bool,
    host_only: bool,
    expiration_date: Option<f64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct BridgeResponse {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    app_running: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    task_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    active_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tasks: Option<Vec<ExtensionTaskSummary>>,
}

impl BridgeResponse {
    fn ok() -> Self {
        Self {
            ok: true,
            message: None,
            status: None,
            app_running: None,
            version: None,
            task_id: None,
            active_count: None,
            tasks: None,
        }
    }

    fn err(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: Some(message.into()),
            status: None,
            app_running: None,
            version: None,
            task_id: None,
            active_count: None,
            tasks: None,
        }
    }
}

fn main() {
    if let Err(error) = run() {
        let _ = writeln!(io::stderr(), "{HOST_NAME}: {error}");
    }
}

fn run() -> Result<(), String> {
    let origin = std::env::args().nth(1).unwrap_or_default();
    let expected_origin = format!("chrome-extension://{EXTENSION_ID}/");
    let expected_origin_without_slash = expected_origin.trim_end_matches('/');
    if origin != expected_origin && origin != expected_origin_without_slash {
        return Err("caller origin is not the SuperDownloader extension".to_string());
    }

    let current_exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::new());
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    loop {
        let Some(payload) = read_message(&mut stdin).map_err(|error| error.to_string())? else {
            return Ok(());
        };

        let response = handle_payload(&payload, &current_exe);

        let encoded = serde_json::to_vec(&response).map_err(|error| error.to_string())?;
        write_message(&mut stdout, &encoded).map_err(|error| error.to_string())?;
    }
}

fn handle_payload(payload: &[u8], host_executable: &std::path::Path) -> BridgeResponse {
    let request = match serde_json::from_slice::<BridgeRequest>(payload) {
        Ok(request) => request,
        Err(error) => return BridgeResponse::err(format!("请求格式无效: {error}")),
    };

    match request.kind.as_str() {
        "ping" => {
            let active = extension_ipc::ping_running_app();
            BridgeResponse {
                ok: true,
                message: None,
                status: Some("connected".to_string()),
                app_running: Some(active.is_some()),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
                task_id: None,
                active_count: active,
                tasks: None,
            }
        }
        "quickDownload" => {
            let Some(url) = request.url.as_deref() else {
                return BridgeResponse::err("缺少要下载的链接");
            };
            match extension_ipc::dispatch_quick_download(
                url,
                request.title,
                request.source,
                request.referer,
                request.direct_media,
                host_executable,
            ) {
                Ok(QuickDownloadDelivery::QueuedInRunningApp {
                    task_id,
                    direct,
                    count,
                }) => BridgeResponse {
                    ok: true,
                    message: Some(if direct {
                        if count > 1 {
                            format!("已极速直链加入 {count} 个下载任务")
                        } else {
                            "已极速直链开始下载".to_string()
                        }
                    } else {
                        "已加入后台下载队列".to_string()
                    }),
                    status: Some("queued".to_string()),
                    app_running: Some(true),
                    version: None,
                    task_id,
                    active_count: Some(count),
                    tasks: None,
                },
                Ok(QuickDownloadDelivery::LaunchedApp) => BridgeResponse {
                    ok: true,
                    message: Some("已在后台启动 SuperDownloader 并开始下载".to_string()),
                    status: Some("launched".to_string()),
                    app_running: Some(false),
                    version: None,
                    task_id: None,
                    active_count: None,
                    tasks: None,
                },
                Err(error) => BridgeResponse::err(error),
            }
        }
        "downloadFile" => {
            let Some(url) = request.url.as_deref() else {
                return BridgeResponse::err("缺少要下载的文件链接");
            };
            match extension_ipc::dispatch_file_download(url, request.filename) {
                Ok(FileDownloadDelivery::QueuedInRunningApp { task_id }) => BridgeResponse {
                    ok: true,
                    message: Some("已由 SuperDownloader 接管下载".to_string()),
                    status: Some("queued".to_string()),
                    app_running: Some(true),
                    version: None,
                    task_id,
                    active_count: Some(1),
                    tasks: None,
                },
                Ok(FileDownloadDelivery::AppNotRunning) => BridgeResponse {
                    ok: false,
                    message: Some("SuperDownloader 未运行，保留浏览器原下载".to_string()),
                    status: Some("offline".to_string()),
                    app_running: Some(false),
                    version: None,
                    task_id: None,
                    active_count: None,
                    tasks: None,
                },
                Err(error) => BridgeResponse::err(error),
            }
        }
        "openUrl" => {
            let Some(url) = request.url.as_deref() else {
                return BridgeResponse::err("缺少要下载的链接");
            };
            match extension_ipc::dispatch_open_url(url, request.source, host_executable) {
                Ok(OpenUrlDelivery::SentToRunningApp) => BridgeResponse {
                    ok: true,
                    message: Some("已在 SuperDownloader 中打开解析".to_string()),
                    status: Some("sent".to_string()),
                    app_running: Some(true),
                    version: None,
                    task_id: None,
                    active_count: None,
                    tasks: None,
                },
                Ok(OpenUrlDelivery::LaunchedApp) => BridgeResponse {
                    ok: true,
                    message: Some("正在启动 SuperDownloader...".to_string()),
                    status: Some("launched".to_string()),
                    app_running: Some(false),
                    version: None,
                    task_id: None,
                    active_count: None,
                    tasks: None,
                },
                Err(error) => BridgeResponse::err(error),
            }
        }
        "getTasks" => match extension_ipc::fetch_running_tasks(request.limit) {
            Ok(snapshot) => BridgeResponse {
                ok: true,
                message: None,
                status: Some("running".to_string()),
                app_running: Some(true),
                version: None,
                task_id: None,
                active_count: Some(snapshot.active_count),
                tasks: Some(snapshot.tasks),
            },
            Err(_) => BridgeResponse {
                ok: true,
                message: None,
                status: Some("offline".to_string()),
                app_running: Some(false),
                version: None,
                task_id: None,
                active_count: Some(0),
                tasks: Some(Vec::new()),
            },
        },
        "taskAction" => {
            let Some(action) = request.action.as_deref() else {
                return BridgeResponse::err("缺少操作类型");
            };
            match extension_ipc::dispatch_task_action(action, request.task_id, host_executable) {
                Ok(()) => BridgeResponse::ok(),
                Err(error) => BridgeResponse::err(error),
            }
        }
        kind => match CookieSite::from_request_kind(kind) {
            Some(site) => {
                let content = to_netscape(site, &request.cookies);
                match tauri_app_lib::browser_cookies::write_cookie_file_for_site(site, &content) {
                    Ok(()) => BridgeResponse::ok(),
                    Err(error) => BridgeResponse::err(format!("无法保存 Cookie 文件: {error}")),
                }
            }
            None => BridgeResponse::err("不支持的请求类型"),
        },
    }
}

fn read_message(reader: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut length = [0u8; 4];
    match reader.read_exact(&mut length) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    let length = u32::from_le_bytes(length) as usize;
    if length > 64 * 1024 * 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "native message is too large",
        ));
    }
    let mut payload = vec![0u8; length];
    reader.read_exact(&mut payload)?;
    Ok(Some(payload))
}

fn write_message(writer: &mut impl Write, payload: &[u8]) -> io::Result<()> {
    let length = u32::try_from(payload.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "native response is too large"))?;
    writer.write_all(&length.to_le_bytes())?;
    writer.write_all(payload)?;
    writer.flush()
}

fn to_netscape(site: CookieSite, cookies: &[BrowserCookie]) -> String {
    let mut lines = Vec::new();
    for cookie in cookies {
        if !site.accepts_domain(&cookie.domain) || !site.accepts_cookie(&cookie.name) {
            continue;
        }
        if [&cookie.domain, &cookie.path, &cookie.name, &cookie.value]
            .iter()
            .any(|value| value.contains(['\t', '\r', '\n']))
        {
            continue;
        }

        let expiration = cookie
            .expiration_date
            .filter(|value| value.is_finite() && *value > 0.0)
            .map(|value| value.floor() as i64)
            .unwrap_or(0);
        lines.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
            cookie.domain,
            if cookie.host_only { "FALSE" } else { "TRUE" },
            cookie.path,
            if cookie.secure { "TRUE" } else { "FALSE" },
            expiration,
            cookie.name,
            cookie.value
        ));
    }

    format!(
        "# Netscape HTTP Cookie File\n# Generated by SuperDownloader. Keep this file private.\n{}\n",
        lines.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cookie(domain: &str, name: &str) -> BrowserCookie {
        BrowserCookie {
            domain: domain.into(),
            path: "/".into(),
            name: name.into(),
            value: "fixture-session".into(),
            secure: true,
            host_only: false,
            expiration_date: Some(2_000_000_000.5),
        }
    }

    #[test]
    fn x_payload_only_exports_login_and_csrf_tokens_from_x() {
        let text = to_netscape(
            CookieSite::Twitter,
            &[
                cookie(".x.com", "auth_token"),
                cookie(".x.com", "ct0"),
                cookie(".x.com", "tracking"),
                cookie(".x.com.evil.example", "auth_token"),
                cookie(".instagram.com", "sessionid"),
                cookie(".x.com", "auth_token\nforged"),
            ],
        );
        assert_eq!(
            text.lines()
                .filter(|line| !line.starts_with('#') && !line.is_empty())
                .count(),
            2
        );
        assert!(text.contains("\tauth_token\tfixture-session"));
        assert!(text.contains("\tct0\tfixture-session"));
        assert!(!text.contains("evil.example"));
        assert!(!text.contains("instagram.com"));
        assert!(!text.contains("forged"));
    }

    #[test]
    fn instagram_payload_keeps_only_instagram_login_cookies() {
        let text = to_netscape(
            CookieSite::Instagram,
            &[
                cookie(".instagram.com", "sessionid"),
                cookie(".instagram.com", "csrftoken"),
                cookie(".youtube.com", "SID"),
                cookie(".instagram.com.evil.example", "sessionid"),
                cookie(".instagram.com", "SID"),
                cookie(".instagram.com", "sessionid\nforged"),
            ],
        );
        assert_eq!(
            text.lines()
                .filter(|line| !line.starts_with('#') && !line.is_empty())
                .count(),
            2
        );
        assert!(text.contains("2000000000\tsessionid\tfixture-session"));
        assert!(!text.contains("youtube.com"));
        assert!(!text.contains("evil.example"));
        assert!(!text.contains("forged"));
    }

    #[test]
    fn youtube_payload_does_not_accept_instagram_sessions() {
        let text = to_netscape(
            CookieSite::YouTube,
            &[
                cookie(".google.com", "SID"),
                cookie(".instagram.com", "sessionid"),
            ],
        );
        assert!(text.contains(".google.com"));
        assert!(!text.contains("instagram.com"));
    }

    #[test]
    fn empty_snapshot_clears_old_sessions_and_round_trips_native_messages() {
        let text = to_netscape(CookieSite::Instagram, &[]);
        assert!(text.starts_with("# Netscape HTTP Cookie File"));
        assert!(!text.contains("sessionid"));
        let mut frame = Vec::new();
        write_message(&mut frame, text.as_bytes()).unwrap();
        assert_eq!(
            read_message(&mut frame.as_slice()).unwrap().unwrap(),
            text.as_bytes()
        );
        assert_eq!(CookieSite::from_request_kind("arbitraryCookies"), None);
    }

    #[test]
    fn ping_and_invalid_download_requests_return_structured_responses() {
        let fake_host = std::path::Path::new("/nonexistent/super-downloader-cookie-host");
        let ping = handle_payload(br#"{"kind":"ping"}"#, fake_host);
        assert!(ping.ok);
        assert_eq!(ping.status.as_deref(), Some("connected"));
        assert!(ping.version.is_some());

        let missing_url = handle_payload(br#"{"kind":"openUrl"}"#, fake_host);
        assert!(!missing_url.ok);

        let bad_quick = handle_payload(
            br#"{"kind":"quickDownload","url":"javascript:alert(1)"}"#,
            fake_host,
        );
        assert!(!bad_quick.ok);

        let bad_direct_host = handle_payload(
            br#"{"kind":"quickDownload","url":"https://x.com/a/status/1","directMedia":[{"url":"https://evil.example/a.jpg"}]}"#,
            fake_host,
        );
        assert!(!bad_direct_host.ok);

        let missing_action = handle_payload(br#"{"kind":"taskAction"}"#, fake_host);
        assert!(!missing_action.ok);
    }
}
