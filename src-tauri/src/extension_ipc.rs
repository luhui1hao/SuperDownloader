use crate::config::AppConfig;
pub use crate::downloader::DirectMediaItem;
use crate::downloader::{
    is_direct_transfer_task, resolve_organized_download_path, sort_tasks_newest_first,
    validate_direct_media_items, DownloadManager, TaskRecord, TaskStatus, TaskType,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

pub const BRIDGE_IPC_FILE_NAME: &str = "bridge-ipc.json";
pub const PENDING_URL_FILE_NAME: &str = "pending-browser-url.json";
pub const BROWSER_OPEN_URL_EVENT: &str = "browser-extension-open-url";

const MAX_IPC_LINE_BYTES: usize = 512 * 1024;
const MAX_URL_LENGTH: usize = 4096;
const PENDING_URL_MAX_AGE_SECS: u64 = 120;
const IPC_TIMEOUT: Duration = Duration::from_millis(2500);

fn default_mode_open() -> String {
    "openUrl".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BrowserUrlRequest {
    pub id: String,
    pub url: String,
    #[serde(default = "default_mode_open")]
    pub mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct_media: Option<Vec<DirectMediaItem>>,
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionTaskSummary {
    pub id: String,
    pub title: String,
    pub url: String,
    pub status: String,
    pub progress: f64,
    pub speed: String,
    pub eta: String,
    pub task_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filepath: Option<String>,
    pub file_missing: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_count: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IpcEndpointFile {
    port: u16,
    token: String,
    pid: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
enum IpcCommand {
    Ping {
        token: String,
    },
    OpenUrl {
        token: String,
        url: String,
        #[serde(default)]
        source: Option<String>,
    },
    QuickDownload {
        token: String,
        url: String,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        source: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        referer: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        direct_media: Option<Vec<DirectMediaItem>>,
    },
    DownloadFile {
        token: String,
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filename: Option<String>,
    },
    GetTasks {
        token: String,
        #[serde(default)]
        limit: Option<usize>,
    },
    TaskAction {
        token: String,
        action: String,
        #[serde(default)]
        task_id: Option<String>,
    },
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct IpcReply {
    ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    task_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active_count: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tasks: Option<Vec<ExtensionTaskSummary>>,
}

impl IpcReply {
    fn ok() -> Self {
        Self {
            ok: true,
            message: None,
            task_id: None,
            active_count: None,
            tasks: None,
        }
    }

    fn err(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: Some(message.into()),
            task_id: None,
            active_count: None,
            tasks: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenUrlDelivery {
    SentToRunningApp,
    LaunchedApp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickDownloadDelivery {
    QueuedInRunningApp {
        task_id: Option<String>,
        direct: bool,
        count: usize,
    },
    LaunchedApp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileDownloadDelivery {
    QueuedInRunningApp { task_id: Option<String> },
    AppNotRunning,
}

#[derive(Debug, Clone)]
pub struct TasksSnapshot {
    pub active_count: usize,
    pub tasks: Vec<ExtensionTaskSummary>,
}

pub struct ExtensionIpcState {
    pending: Arc<Mutex<Option<BrowserUrlRequest>>>,
    endpoint_path: PathBuf,
    port: u16,
    pid: u32,
    shutdown: Arc<AtomicBool>,
}

impl ExtensionIpcState {
    pub fn consume_pending(&self) -> Option<BrowserUrlRequest> {
        let mut guard = self.pending.lock().ok()?;
        guard.take()
    }

    pub fn shutdown(&self) {
        self.shutdown.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect_timeout(
            &SocketAddr::from(([127, 0, 0, 1], self.port)),
            Duration::from_millis(150),
        );
        cleanup_endpoint_file(&self.endpoint_path, self.pid);
    }
}

pub fn bridge_ipc_path() -> PathBuf {
    AppConfig::config_path().with_file_name(BRIDGE_IPC_FILE_NAME)
}

pub fn pending_url_path() -> PathBuf {
    AppConfig::config_path().with_file_name(PENDING_URL_FILE_NAME)
}

pub fn validate_browser_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("链接不能为空".to_string());
    }
    if trimmed.len() > MAX_URL_LENGTH {
        return Err("链接长度超出限制".to_string());
    }
    if trimmed.chars().any(char::is_control) {
        return Err("链接包含无效字符".to_string());
    }
    let parsed = url::Url::parse(trimmed).map_err(|_| "链接格式无效".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err("仅支持 http 或 https 链接".to_string());
    }
    Ok(trimmed.to_string())
}

fn unix_timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn normalize_optional_text(value: Option<String>, max_len: usize) -> Option<String> {
    value.and_then(|raw| {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
            None
        } else {
            Some(trimmed.chars().take(max_len).collect())
        }
    })
}

fn normalize_optional_referer(value: Option<String>) -> Option<String> {
    value
        .as_deref()
        .and_then(|raw| validate_browser_url(raw).ok())
}

fn new_request(
    url: String,
    mode: &str,
    title: Option<String>,
    source: Option<String>,
    referer: Option<String>,
    direct_media: Option<Vec<DirectMediaItem>>,
) -> BrowserUrlRequest {
    BrowserUrlRequest {
        id: uuid::Uuid::new_v4().to_string(),
        url,
        mode: mode.to_string(),
        title: normalize_optional_text(title, 200),
        source: normalize_optional_text(source, 64),
        referer: normalize_optional_referer(referer),
        direct_media: direct_media.filter(|items| !items.is_empty()),
        created_at: unix_timestamp_secs(),
    }
}

fn take_pending_file(path: &Path) -> Option<BrowserUrlRequest> {
    let raw = fs::read(path).ok()?;
    let _ = fs::remove_file(path);
    let request: BrowserUrlRequest = serde_json::from_slice(&raw).ok()?;
    let now = unix_timestamp_secs();
    if now.saturating_sub(request.created_at) > PENDING_URL_MAX_AGE_SECS {
        return None;
    }
    validate_browser_url(&request.url).ok()?;
    Some(request)
}

fn write_pending_file(path: &Path, request: &BrowserUrlRequest) -> Result<(), String> {
    let payload = serde_json::to_vec(request).map_err(|error| error.to_string())?;
    crate::atomic_file::write(path, &payload)
        .map_err(|error| format!("无法保存待解析链接: {error}"))
}

fn cleanup_endpoint_file(path: &Path, expected_pid: u32) {
    if let Ok(raw) = fs::read(path) {
        if let Ok(info) = serde_json::from_slice::<IpcEndpointFile>(&raw) {
            if info.pid == expected_pid {
                let _ = fs::remove_file(path);
            }
        }
    }
}

#[cfg(unix)]
fn restrict_file_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict_file_permissions(_path: &Path) {}

fn status_name(status: &TaskStatus) -> &'static str {
    match status {
        TaskStatus::Pending => "Pending",
        TaskStatus::Downloading => "Downloading",
        TaskStatus::Paused => "Paused",
        TaskStatus::Completed => "Completed",
        TaskStatus::Failed => "Failed",
        TaskStatus::Cancelled => "Cancelled",
    }
}

fn task_type_name(task_type: &TaskType) -> &'static str {
    match task_type {
        TaskType::Video => "Video",
        TaskType::Image => "Image",
        TaskType::File => "File",
        TaskType::Torrent => "Torrent",
    }
}

fn spawn_quick_download(
    app: &tauri::AppHandle,
    url: String,
    title: Option<String>,
    referer: Option<String>,
    direct_media: Option<Vec<DirectMediaItem>>,
) -> Result<(String, bool, usize), String> {
    let config = AppConfig::load();
    if let Some(items) = direct_media.filter(|items| !items.is_empty()) {
        let validated_items = validate_direct_media_items(&items)?;
        let count = validated_items.len();
        let app_for_direct = app.clone();
        let task_ids = tauri::async_runtime::block_on(async move {
            let manager = app_for_direct.state::<DownloadManager>();
            manager
                .start_direct_media_download(&app_for_direct, &url, title, validated_items, &config)
                .await
        })?;
        let first_id = task_ids.into_iter().next().unwrap_or_default();
        return Ok((first_id, true, count));
    }

    let app_for_begin = app.clone();
    let (placeholder_id, normalized_url) = tauri::async_runtime::block_on(async move {
        let manager = app_for_begin.state::<DownloadManager>();
        manager
            .begin_quick_download(&app_for_begin, &url, title, &config)
            .await
    })?;

    let app_for_finish = app.clone();
    let finish_id = placeholder_id.clone();
    let finish_config = AppConfig::load();
    let finish_referer = normalize_optional_referer(referer);
    tauri::async_runtime::spawn(async move {
        let manager = app_for_finish.state::<DownloadManager>();
        manager
            .finish_quick_download(
                &app_for_finish,
                &finish_id,
                &normalized_url,
                finish_referer,
                &finish_config,
            )
            .await;
    });

    Ok((placeholder_id, false, 1))
}

fn spawn_file_download(
    app: &tauri::AppHandle,
    url: String,
    filename: Option<String>,
) -> Result<String, String> {
    let config = AppConfig::load();
    config.validate()?;
    let download_dir = resolve_organized_download_path(
        &config.download_path,
        &config.organize_mode,
        &url,
        None,
    )?;
    std::fs::create_dir_all(&download_dir)
        .map_err(|error| format!("无法创建下载目录: {error}"))?;
    let clean_filename = normalize_optional_text(filename, 200);
    let app_for_file = app.clone();
    tauri::async_runtime::block_on(async move {
        let manager = app_for_file.state::<DownloadManager>();
        manager
            .start_file_download(
                &app_for_file,
                &url,
                clean_filename,
                &download_dir,
                &config.proxy,
                config.max_concurrent,
                config.file_download_concurrency,
                config.speed_limit_kbps,
            )
            .await
    })
}

fn collect_task_summaries(app: &tauri::AppHandle, limit: usize) -> (usize, Vec<ExtensionTaskSummary>) {
    let clamped = limit.clamp(1, 30);
    let download_path = AppConfig::load().download_path;
    let app_clone = app.clone();
    let mut tasks = tauri::async_runtime::block_on(async move {
        let manager = app_clone.state::<DownloadManager>();
        let guard = manager.tasks.lock().await;
        guard.values().cloned().collect::<Vec<_>>()
    });
    sort_tasks_newest_first(&mut tasks);

    let active_count = tasks
        .iter()
        .filter(|task| matches!(task.status, TaskStatus::Pending | TaskStatus::Downloading))
        .count();

    let summaries = tasks
        .into_iter()
        .take(clamped)
        .map(|task| {
            let record = TaskRecord::new(task, &download_path);
            let t = record.task;
            ExtensionTaskSummary {
                id: t.id,
                title: t.title,
                url: t.url,
                status: status_name(&t.status).to_string(),
                progress: t.progress,
                speed: t.speed,
                eta: t.eta,
                task_type: task_type_name(&t.task_type).to_string(),
                error: t.error,
                filepath: t.filepath,
                file_missing: record.file_missing,
                group_id: t.group_id,
                group_title: t.group_title,
                group_count: t.group_count,
            }
        })
        .collect();

    (active_count, summaries)
}

fn perform_task_action(
    app: &tauri::AppHandle,
    action: &str,
    task_id: Option<&str>,
) -> Result<(), String> {
    if action == "showApp" {
        focus_main_window(app);
        return Ok(());
    }
    let Some(task_id) = task_id.filter(|value| !value.trim().is_empty()) else {
        return Err("缺少任务 ID".to_string());
    };
    let task_id = task_id.to_string();
    let app_clone = app.clone();
    let action_owned = action.to_string();

    tauri::async_runtime::block_on(async move {
        let manager = app_clone.state::<DownloadManager>();
        match action_owned.as_str() {
            "open" => {
                let filepath = manager.completed_filepath(&task_id).await?;
                app_clone
                    .opener()
                    .open_path(filepath.to_string_lossy().to_string(), None::<String>)
                    .map_err(|error| format!("无法打开文件: {error}"))
            }
            "reveal" => {
                let filepath = manager.completed_filepath(&task_id).await?;
                app_clone
                    .opener()
                    .reveal_item_in_dir(filepath)
                    .map_err(|error| format!("无法定位文件: {error}"))
            }
            "cancel" => {
                let target = {
                    let guard = manager.tasks.lock().await;
                    guard
                        .get(&task_id)
                        .map(|task| (task.task_type.clone(), is_direct_transfer_task(task)))
                };
                match target {
                    Some((_, true)) => manager.cancel_file_download(&app_clone, &task_id).await,
                    Some((TaskType::Torrent, false)) => {
                        manager.cancel_torrent_download(&app_clone, &task_id).await
                    }
                    Some((_, false)) => manager.cancel_download(&app_clone, &task_id).await,
                    None => Err("找不到该任务".to_string()),
                }
            }
            "retry" => {
                let config = AppConfig::load();
                config.validate()?;
                std::fs::create_dir_all(&config.download_path)
                    .map_err(|error| format!("无法创建下载目录: {error}"))?;
                let original = {
                    let guard = manager.tasks.lock().await;
                    guard
                        .get(&task_id)
                        .cloned()
                        .ok_or_else(|| "找不到该任务".to_string())?
                };
                if is_direct_transfer_task(&original) {
                    manager
                        .retry_file_download(
                            &app_clone,
                            &task_id,
                            &config.proxy,
                            config.file_download_concurrency,
                            config.speed_limit_kbps,
                        )
                        .await
                } else if original.task_type == TaskType::Torrent {
                    manager
                        .resume_torrent_download(
                            &app_clone,
                            &task_id,
                            &config.download_path,
                            &config.proxy,
                        )
                        .await
                } else {
                    let _ = manager.retry_media_task(&app_clone, original, &config).await?;
                    let _ = manager.remove_task(&task_id).await;
                    Ok(())
                }
            }
            _ => Err("不支持的任务操作".to_string()),
        }
    })
}

pub fn start_server(app: tauri::AppHandle) -> Result<ExtensionIpcState, String> {
    let endpoint_path = bridge_ipc_path();
    let pending_path = pending_url_path();
    let mut initial_pending = take_pending_file(&pending_path);

    if let Some(request) = initial_pending.as_ref() {
        if request.mode == "quickDownload" {
            let url = request.url.clone();
            let title = request.title.clone();
            let referer = request.referer.clone();
            let direct_media = request.direct_media.clone();
            let startup_app = app.clone();
            tauri::async_runtime::spawn(async move {
                let config = AppConfig::load();
                let manager = startup_app.state::<DownloadManager>();
                if let Some(items) = direct_media.filter(|items| !items.is_empty()) {
                    let _ = manager
                        .start_direct_media_download(&startup_app, &url, title, items, &config)
                        .await;
                    return;
                }
                if let Ok((placeholder_id, normalized)) = manager
                    .begin_quick_download(&startup_app, &url, title, &config)
                    .await
                {
                    manager
                        .finish_quick_download(
                            &startup_app,
                            &placeholder_id,
                            &normalized,
                            referer,
                            &config,
                        )
                        .await;
                }
            });
            initial_pending = None;
        }
    }

    let pending = Arc::new(Mutex::new(initial_pending));

    let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .map_err(|error| format!("无法启动浏览器扩展本地通信服务: {error}"))?;
    let port = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    let token = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let pid = std::process::id();

    let endpoint = IpcEndpointFile {
        port,
        token: token.clone(),
        pid,
    };
    let encoded = serde_json::to_vec_pretty(&endpoint).map_err(|error| error.to_string())?;
    crate::atomic_file::write(&endpoint_path, &encoded)
        .map_err(|error| format!("无法写入扩展通信配置: {error}"))?;
    restrict_file_permissions(&endpoint_path);

    let shutdown = Arc::new(AtomicBool::new(false));
    let thread_shutdown = Arc::clone(&shutdown);
    let thread_pending = Arc::clone(&pending);

    std::thread::Builder::new()
        .name("extension-ipc".to_string())
        .spawn(move || {
            for stream in listener.incoming() {
                if thread_shutdown.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(stream) = stream else {
                    continue;
                };
                handle_connection(stream, &token, |command| match command {
                    IpcCommand::Ping { .. } => {
                        let (active_count, _) = collect_task_summaries(&app, 1);
                        IpcReply {
                            ok: true,
                            message: None,
                            task_id: None,
                            active_count: Some(active_count),
                            tasks: None,
                        }
                    }
                    IpcCommand::OpenUrl { url, source, .. } => match validate_browser_url(&url) {
                        Ok(validated) => {
                            let request =
                                new_request(validated, "openUrl", None, source, None, None);
                            if let Ok(mut guard) = thread_pending.lock() {
                                *guard = Some(request.clone());
                            }
                            focus_main_window(&app);
                            let _ = app.emit(BROWSER_OPEN_URL_EVENT, request);
                            IpcReply::ok()
                        }
                        Err(message) => IpcReply::err(message),
                    },
                    IpcCommand::QuickDownload {
                        url,
                        title,
                        referer,
                        direct_media,
                        ..
                    } => match validate_browser_url(&url) {
                        Ok(validated) => {
                            let clean_title = normalize_optional_text(title, 200);
                            match spawn_quick_download(
                                &app,
                                validated,
                                clean_title,
                                referer,
                                direct_media,
                            ) {
                                Ok((task_id, direct, count)) => IpcReply {
                                    ok: true,
                                    message: Some(if direct {
                                        if count > 1 {
                                            format!("已极速直链加入 {count} 个下载任务")
                                        } else {
                                            "已极速直链开始下载".to_string()
                                        }
                                    } else {
                                        "已开始后台下载".to_string()
                                    }),
                                    task_id: Some(task_id),
                                    active_count: Some(count),
                                    tasks: None,
                                },
                                Err(error) => IpcReply::err(error),
                            }
                        }
                        Err(message) => IpcReply::err(message),
                    },
                    IpcCommand::DownloadFile { url, filename, .. } => {
                        match validate_browser_url(&url) {
                            Ok(validated) => match spawn_file_download(&app, validated, filename) {
                                Ok(task_id) => IpcReply {
                                    ok: true,
                                    message: Some("已由 SuperDownloader 接管多线程下载".to_string()),
                                    task_id: Some(task_id),
                                    active_count: Some(1),
                                    tasks: None,
                                },
                                Err(error) => IpcReply::err(error),
                            },
                            Err(message) => IpcReply::err(message),
                        }
                    }
                    IpcCommand::GetTasks { limit, .. } => {
                        let (active_count, tasks) =
                            collect_task_summaries(&app, limit.unwrap_or(15));
                        IpcReply {
                            ok: true,
                            message: None,
                            task_id: None,
                            active_count: Some(active_count),
                            tasks: Some(tasks),
                        }
                    }
                    IpcCommand::TaskAction {
                        action, task_id, ..
                    } => match perform_task_action(&app, &action, task_id.as_deref()) {
                        Ok(()) => IpcReply::ok(),
                        Err(error) => IpcReply::err(error),
                    },
                });
            }
        })
        .map_err(|error| format!("无法启动扩展通信线程: {error}"))?;

    Ok(ExtensionIpcState {
        pending,
        endpoint_path,
        port,
        pid,
        shutdown,
    })
}

fn focus_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn command_token(command: &IpcCommand) -> &str {
    match command {
        IpcCommand::Ping { token }
        | IpcCommand::OpenUrl { token, .. }
        | IpcCommand::QuickDownload { token, .. }
        | IpcCommand::DownloadFile { token, .. }
        | IpcCommand::GetTasks { token, .. }
        | IpcCommand::TaskAction { token, .. } => token,
    }
}

fn handle_connection<F>(mut stream: TcpStream, expected_token: &str, handler: F)
where
    F: FnOnce(IpcCommand) -> IpcReply,
{
    let _ = stream.set_read_timeout(Some(IPC_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IPC_TIMEOUT));

    let mut line = String::new();
    let read_result = {
        let mut reader = BufReader::new((&stream).take(MAX_IPC_LINE_BYTES as u64));
        reader.read_line(&mut line)
    };
    if read_result.is_err() || line.trim().is_empty() {
        return;
    }

    let reply = match serde_json::from_str::<IpcCommand>(line.trim()) {
        Ok(command) if command_token(&command) == expected_token => handler(command),
        Ok(_) => IpcReply::err("身份验证失败"),
        Err(_) => IpcReply::err("无效的本地通信请求"),
    };

    if let Ok(mut encoded) = serde_json::to_vec(&reply) {
        encoded.push(b'\n');
        let _ = stream.write_all(&encoded);
        let _ = stream.flush();
    }
}

fn send_ipc_command(
    endpoint_path: &Path,
    command_fn: impl FnOnce(String) -> IpcCommand,
) -> Result<IpcReply, String> {
    let raw = fs::read(endpoint_path).map_err(|error| error.to_string())?;
    let endpoint: IpcEndpointFile =
        serde_json::from_slice(&raw).map_err(|error| error.to_string())?;
    let mut stream = TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], endpoint.port)),
        IPC_TIMEOUT,
    )
    .map_err(|error| error.to_string())?;
    let _ = stream.set_read_timeout(Some(IPC_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IPC_TIMEOUT));

    let command = command_fn(endpoint.token);
    let mut payload = serde_json::to_vec(&command).map_err(|error| error.to_string())?;
    payload.push(b'\n');
    stream
        .write_all(&payload)
        .map_err(|error| error.to_string())?;
    stream.flush().map_err(|error| error.to_string())?;

    let mut response_line = String::new();
    let mut reader = BufReader::new(stream.take(MAX_IPC_LINE_BYTES as u64));
    reader
        .read_line(&mut response_line)
        .map_err(|error| error.to_string())?;
    serde_json::from_str::<IpcReply>(response_line.trim()).map_err(|error| error.to_string())
}

pub fn ping_running_app() -> Option<usize> {
    ping_running_app_at(&bridge_ipc_path())
}

fn ping_running_app_at(endpoint_path: &Path) -> Option<usize> {
    send_ipc_command(endpoint_path, |token| IpcCommand::Ping { token })
        .ok()
        .filter(|reply| reply.ok)
        .map(|reply| reply.active_count.unwrap_or(0))
}

pub fn fetch_running_tasks(limit: Option<usize>) -> Result<TasksSnapshot, String> {
    let reply = send_ipc_command(&bridge_ipc_path(), |token| IpcCommand::GetTasks {
        token,
        limit,
    })?;
    if !reply.ok {
        return Err(reply.message.unwrap_or_else(|| "无法获取任务列表".to_string()));
    }
    Ok(TasksSnapshot {
        active_count: reply.active_count.unwrap_or(0),
        tasks: reply.tasks.unwrap_or_default(),
    })
}

pub fn dispatch_task_action(
    action: &str,
    task_id: Option<String>,
    host_executable: &Path,
) -> Result<(), String> {
    if action == "showApp" {
        if let Ok(reply) = send_ipc_command(&bridge_ipc_path(), |token| IpcCommand::TaskAction {
            token,
            action: "showApp".to_string(),
            task_id: None,
        }) {
            if reply.ok {
                return Ok(());
            }
        }
        return launch_desktop_app(host_executable, false);
    }

    let reply = send_ipc_command(&bridge_ipc_path(), |token| IpcCommand::TaskAction {
        token,
        action: action.to_string(),
        task_id,
    })
    .map_err(|_| "SuperDownloader 桌面端未运行".to_string())?;
    if reply.ok {
        Ok(())
    } else {
        Err(reply.message.unwrap_or_else(|| "操作失败".to_string()))
    }
}

pub fn dispatch_open_url(
    url: &str,
    source: Option<String>,
    host_executable: &Path,
) -> Result<OpenUrlDelivery, String> {
    let validated = validate_browser_url(url)?;
    let endpoint_path = bridge_ipc_path();
    let source_for_ipc = normalize_optional_text(source.clone(), 64);
    if let Ok(reply) = send_ipc_command(&endpoint_path, |token| IpcCommand::OpenUrl {
        token,
        url: validated.clone(),
        source: source_for_ipc,
    }) {
        if reply.ok {
            return Ok(OpenUrlDelivery::SentToRunningApp);
        }
        return Err(reply
            .message
            .unwrap_or_else(|| "桌面端拒绝了该链接".to_string()));
    }

    let request = new_request(validated, "openUrl", None, source, None, None);
    write_pending_file(&pending_url_path(), &request)?;
    launch_desktop_app(host_executable, false)?;
    Ok(OpenUrlDelivery::LaunchedApp)
}

pub fn dispatch_quick_download(
    url: &str,
    title: Option<String>,
    source: Option<String>,
    referer: Option<String>,
    direct_media: Option<Vec<DirectMediaItem>>,
    host_executable: &Path,
) -> Result<QuickDownloadDelivery, String> {
    let validated = validate_browser_url(url)?;
    let validated_referer = normalize_optional_referer(referer);
    let validated_direct = match direct_media.filter(|items| !items.is_empty()) {
        Some(items) => Some(validate_direct_media_items(&items)?),
        None => None,
    };
    let is_direct = validated_direct.is_some();
    let direct_count = validated_direct.as_ref().map_or(1, Vec::len);
    let endpoint_path = bridge_ipc_path();
    let title_for_ipc = normalize_optional_text(title.clone(), 200);
    let source_for_ipc = normalize_optional_text(source.clone(), 64);
    let referer_for_ipc = validated_referer.clone();
    let direct_for_ipc = validated_direct.clone();
    if let Ok(reply) = send_ipc_command(&endpoint_path, |token| IpcCommand::QuickDownload {
        token,
        url: validated.clone(),
        title: title_for_ipc,
        source: source_for_ipc,
        referer: referer_for_ipc,
        direct_media: direct_for_ipc,
    }) {
        if reply.ok {
            return Ok(QuickDownloadDelivery::QueuedInRunningApp {
                task_id: reply.task_id,
                direct: is_direct,
                count: reply.active_count.unwrap_or(direct_count),
            });
        }
        return Err(reply
            .message
            .unwrap_or_else(|| "桌面端未能加入下载队列".to_string()));
    }

    let request = new_request(
        validated,
        "quickDownload",
        title,
        source,
        validated_referer,
        validated_direct,
    );
    write_pending_file(&pending_url_path(), &request)?;
    launch_desktop_app(host_executable, true)?;
    Ok(QuickDownloadDelivery::LaunchedApp)
}

pub fn dispatch_file_download(
    url: &str,
    filename: Option<String>,
) -> Result<FileDownloadDelivery, String> {
    let validated = validate_browser_url(url)?;
    let clean_filename = normalize_optional_text(filename, 200);
    let endpoint_path = bridge_ipc_path();
    match send_ipc_command(&endpoint_path, |token| IpcCommand::DownloadFile {
        token,
        url: validated.clone(),
        filename: clean_filename,
    }) {
        Ok(reply) if reply.ok => Ok(FileDownloadDelivery::QueuedInRunningApp {
            task_id: reply.task_id,
        }),
        Ok(reply) => Err(reply
            .message
            .unwrap_or_else(|| "桌面端未能接管此文件下载".to_string())),
        Err(_) => Ok(FileDownloadDelivery::AppNotRunning),
    }
}

fn launch_desktop_app(host_executable: &Path, background: bool) -> Result<(), String> {
    let app_dir = host_executable
        .parent()
        .ok_or_else(|| "无法定位 SuperDownloader 安装目录".to_string())?;

    #[cfg(target_os = "macos")]
    {
        if let Some(bundle_path) = macos_app_bundle(app_dir) {
            let mut cmd = Command::new("open");
            if background {
                cmd.arg("-g");
            }
            cmd.arg("-a")
                .arg(&bundle_path)
                .spawn()
                .map_err(|error| format!("无法启动 SuperDownloader: {error}"))?;
            return Ok(());
        }
    }

    let _ = background;
    let desktop_binary = desktop_executable_in_dir(app_dir);
    if !desktop_binary.is_file() {
        return Err("未找到 SuperDownloader 主程序，请确认应用已正确安装".to_string());
    }

    let mut command = Command::new(&desktop_binary);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        command.creation_flags(DETACHED_PROCESS);
    }
    command
        .spawn()
        .map_err(|error| format!("无法启动 SuperDownloader: {error}"))?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn macos_app_bundle(app_dir: &Path) -> Option<PathBuf> {
    if app_dir.file_name().and_then(|name| name.to_str()) != Some("MacOS") {
        return None;
    }
    let contents = app_dir.parent()?;
    if contents.file_name().and_then(|name| name.to_str()) != Some("Contents") {
        return None;
    }
    let bundle = contents.parent()?;
    if bundle.extension().and_then(|ext| ext.to_str()) == Some("app") {
        Some(bundle.to_path_buf())
    } else {
        None
    }
}

fn desktop_executable_in_dir(app_dir: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        for candidate in ["SuperDownloader.exe", "super-downloader.exe"] {
            let path = app_dir.join(candidate);
            if path.is_file() {
                return path;
            }
        }
        app_dir.join("super-downloader.exe")
    }
    #[cfg(not(windows))]
    {
        for candidate in ["SuperDownloader", "super-downloader"] {
            let path = app_dir.join(candidate);
            if path.is_file() {
                return path;
            }
        }
        app_dir.join("super-downloader")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_http_and_https_urls_only() {
        assert_eq!(
            validate_browser_url("  https://www.youtube.com/watch?v=dQw4w9WgXcQ  ").unwrap(),
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        );
        assert!(validate_browser_url("javascript:alert(1)").is_err());
        assert!(validate_browser_url("file:///etc/passwd").is_err());
        assert!(validate_browser_url("https://example.com/\nfoo").is_err());
        assert!(validate_browser_url("").is_err());
    }

    #[test]
    fn round_trips_ping_quick_download_and_open_url_over_loopback_with_token() {
        let dir = std::env::temp_dir().join(format!("sd-ipc-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let endpoint_path = dir.join(BRIDGE_IPC_FILE_NAME);

        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
        let port = listener.local_addr().unwrap().port();
        let token = "secret-session-token".to_string();
        let endpoint = IpcEndpointFile {
            port,
            token: token.clone(),
            pid: std::process::id(),
        };
        crate::atomic_file::write(&endpoint_path, &serde_json::to_vec(&endpoint).unwrap()).unwrap();

        let received = Arc::new(Mutex::new(Vec::<String>::new()));
        let received_clone = Arc::clone(&received);
        let server = std::thread::spawn(move || {
            for _ in 0..5 {
                let (stream, _) = listener.accept().unwrap();
                let rec = Arc::clone(&received_clone);
                handle_connection(stream, &token, move |command| match command {
                    IpcCommand::Ping { .. } => IpcReply {
                        ok: true,
                        message: None,
                        task_id: None,
                        active_count: Some(2),
                        tasks: None,
                    },
                    IpcCommand::QuickDownload { url, referer, .. } => {
                        rec.lock()
                            .unwrap()
                            .push(format!("quick:{url}:{}", referer.unwrap_or_default()));
                        IpcReply {
                            ok: true,
                            message: None,
                            task_id: Some("task-42".to_string()),
                            active_count: None,
                            tasks: None,
                        }
                    }
                    IpcCommand::DownloadFile { url, filename, .. } => {
                        rec.lock()
                            .unwrap()
                            .push(format!("file:{url}:{}", filename.unwrap_or_default()));
                        IpcReply {
                            ok: true,
                            message: None,
                            task_id: Some("file-7".to_string()),
                            active_count: Some(1),
                            tasks: None,
                        }
                    }
                    IpcCommand::OpenUrl { url, .. } => {
                        rec.lock().unwrap().push(format!("open:{url}"));
                        IpcReply::ok()
                    }
                    _ => IpcReply::err("unexpected"),
                });
            }
        });

        assert_eq!(ping_running_app_at(&endpoint_path), Some(2));

        let quick_reply = send_ipc_command(&endpoint_path, |tok| IpcCommand::QuickDownload {
            token: tok,
            url: "https://x.com/user/status/12345".to_string(),
            title: Some("Demo tweet".to_string()),
            source: Some("twitter".to_string()),
            referer: Some("https://x.com/home".to_string()),
            direct_media: Some(vec![DirectMediaItem {
                url: "https://pbs.twimg.com/media/Abc123?format=jpg&name=orig".to_string(),
                filename: Some("user-12345-img1.jpg".to_string()),
                media_type: Some("image".to_string()),
                thumbnail: None,
            }]),
        })
        .unwrap();
        assert!(quick_reply.ok);
        assert_eq!(quick_reply.task_id.as_deref(), Some("task-42"));

        let file_reply = send_ipc_command(&endpoint_path, |tok| IpcCommand::DownloadFile {
            token: tok,
            url: "https://cdn.example.com/archive.zip".to_string(),
            filename: Some("archive.zip".to_string()),
        })
        .unwrap();
        assert!(file_reply.ok);
        assert_eq!(file_reply.task_id.as_deref(), Some("file-7"));

        let open_reply = send_ipc_command(&endpoint_path, |tok| IpcCommand::OpenUrl {
            token: tok,
            url: "https://www.youtube.com/watch?v=abc".to_string(),
            source: Some("youtube".to_string()),
        })
        .unwrap();
        assert!(open_reply.ok);

        let bad_token_reply = send_ipc_command(&endpoint_path, |_| IpcCommand::OpenUrl {
            token: "wrong-token".to_string(),
            url: "https://x.com/user/status/999".to_string(),
            source: None,
        })
        .unwrap();
        assert!(!bad_token_reply.ok);

        server.join().unwrap();
        let items = received.lock().unwrap();
        assert_eq!(
            items.as_slice(),
            &[
                "quick:https://x.com/user/status/12345:https://x.com/home".to_string(),
                "file:https://cdn.example.com/archive.zip:archive.zip".to_string(),
                "open:https://www.youtube.com/watch?v=abc".to_string(),
            ]
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn takes_fresh_pending_file_and_drops_expired_one() {
        let dir = std::env::temp_dir().join(format!("sd-pending-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(PENDING_URL_FILE_NAME);

        let fresh = new_request(
            "https://www.bilibili.com/video/BV1xx411c7mD".to_string(),
            "quickDownload",
            Some("Bilibili video".to_string()),
            Some("bilibili".to_string()),
            Some("https://www.bilibili.com/".to_string()),
            None,
        );
        write_pending_file(&path, &fresh).unwrap();
        let loaded = take_pending_file(&path).unwrap();
        assert_eq!(loaded.url, fresh.url);
        assert_eq!(loaded.mode, "quickDownload");
        assert_eq!(loaded.referer.as_deref(), Some("https://www.bilibili.com/"));
        assert!(!path.exists());

        let stale = BrowserUrlRequest {
            id: "stale-id".to_string(),
            url: "https://www.youtube.com/watch?v=old".to_string(),
            mode: "openUrl".to_string(),
            title: None,
            source: None,
            referer: None,
            direct_media: None,
            created_at: unix_timestamp_secs().saturating_sub(PENDING_URL_MAX_AGE_SECS + 10),
        };
        write_pending_file(&path, &stale).unwrap();
        assert!(take_pending_file(&path).is_none());
        assert!(!path.exists());

        fs::remove_dir_all(&dir).unwrap();
    }
}
