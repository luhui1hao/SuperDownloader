use crate::aria2::{Aria2Client, Aria2TaskStatus};
use crate::config::AppConfig;
use crate::direct_file::{self, TransferError};
use crate::qbittorrent::{QbittorrentClient, QbittorrentTaskStatus};
use crate::task_store::{load_tasks_from_path, persist_tasks_to_path, task_history_path};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{watch, Mutex, RwLock};

const FILEPATH_MARKER: &str = "__SUPER_DOWNLOADER_FILE__";
const AUTH_REQUIRED_MARKER: &str = "AUTH_REQUIRED:";
const BROWSER_COOKIE_ERROR_MARKER: &str = "BROWSER_COOKIE_ERROR:";
const BROWSER_COOKIE_ENCRYPTED_MARKER: &str = "BROWSER_COOKIE_ENCRYPTED:";
const DOUYIN_SESSION_ERROR_MARKER: &str = "DOUYIN_SESSION_ERROR:";
const DRM_PROTECTED_MARKER: &str = "DRM_PROTECTED:";
const MAX_ERROR_LINES: usize = 8;
const ZHIHU_DOWNLOAD_MAX_ATTEMPTS: usize = 3;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn hidden_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command.kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoFormat {
    pub format_id: String,
    pub ext: String,
    pub height: Option<u32>,
    pub width: Option<u32>,
    pub fps: Option<f64>,
    pub filesize: Option<u64>,
    pub format_note: Option<String>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum MediaType {
    #[default]
    Video,
    Image,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoInfo {
    pub id: String,
    pub title: String,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    pub uploader: Option<String>,
    pub webpage_url: String,
    pub playlist_url: Option<String>,
    pub playlist_title: Option<String>,
    pub formats: Vec<VideoFormat>,
    pub media_type: MediaType,
    pub is_playlist: bool,
    pub playlist_count: Option<u32>,
    pub current_index: Option<u32>,
    pub ffmpeg_available: bool,
    pub browser_used: Option<String>,
    pub browser_cookie_file: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TaskStatus {
    Pending,
    Downloading,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TaskType {
    #[default]
    Video,
    Image,
    File,
    Torrent,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TorrentEngine {
    #[default]
    Aria2,
    Qbittorrent,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DirectMediaItem {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
}

pub fn is_direct_transfer_task(task: &DownloadTask) -> bool {
    task.task_type == TaskType::File || task.format_id == "direct"
}

pub fn validate_direct_media_items(
    items: &[DirectMediaItem],
) -> Result<Vec<DirectMediaItem>, String> {
    if items.is_empty() {
        return Err("直链媒体列表不能为空".to_string());
    }
    if items.len() > 20 {
        return Err("直链媒体数量超出单次限制".to_string());
    }

    let mut seen = HashSet::new();
    let mut validated = Vec::with_capacity(items.len());
    for item in items {
        let trimmed = item.url.trim();
        if trimmed.is_empty() || trimmed.len() > 4096 || trimmed.chars().any(char::is_control) {
            return Err("直链媒体地址无效".to_string());
        }
        let parsed = url::Url::parse(trimmed).map_err(|_| "直链媒体地址格式无效".to_string())?;
        if parsed.scheme() != "https" {
            return Err("直链媒体仅支持 https 链接".to_string());
        }
        let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
        if !matches!(host.as_str(), "pbs.twimg.com" | "video.twimg.com") {
            return Err("不支持的直链媒体域名".to_string());
        }
        if !seen.insert(trimmed.to_string()) {
            continue;
        }
        let filename = item
            .filename
            .as_deref()
            .map(sanitize_filename)
            .filter(|name| !name.is_empty())
            .map(|name| name.chars().take(180).collect());
        let media_type = item.media_type.as_deref().and_then(|kind| {
            match kind.trim().to_ascii_lowercase().as_str() {
                "image" => Some("image".to_string()),
                "gif" => Some("gif".to_string()),
                "video" => Some("video".to_string()),
                _ => None,
            }
        });
        let thumbnail = item.thumbnail.as_deref().and_then(|raw| {
            let thumb = raw.trim();
            let parsed_thumb = url::Url::parse(thumb).ok()?;
            let thumb_host = parsed_thumb.host_str()?.to_ascii_lowercase();
            (parsed_thumb.scheme() == "https"
                && matches!(thumb_host.as_str(), "pbs.twimg.com" | "video.twimg.com")
                && thumb.len() <= 4096
                && !thumb.chars().any(char::is_control))
            .then(|| thumb.to_string())
        });
        validated.push(DirectMediaItem {
            url: trimmed.to_string(),
            filename,
            media_type,
            thumbnail,
        });
    }

    if validated.is_empty() {
        return Err("未找到有效的直链媒体地址".to_string());
    }
    Ok(validated)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub task_id: String,
    pub percent: f64,
    pub speed: String,
    pub eta: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub status: TaskStatus,
    pub filepath: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transfer_lanes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fragments: Option<FragmentProgress>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct FragmentProgress {
    completed: u64,
    total: Option<u64>,
    parallelism: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadTask {
    pub id: String,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    completed_at: Option<u64>,
    pub url: String,
    #[serde(default)]
    pub task_type: TaskType,
    pub title: String,
    pub format_id: String,
    #[serde(default)]
    pub is_playlist: bool,
    #[serde(default)]
    pub playlist_index: Option<u32>,
    #[serde(default)]
    pub playlist_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_count: Option<u32>,
    pub status: TaskStatus,
    pub progress: f64,
    pub speed: String,
    pub eta: String,
    pub error: Option<String>,
    pub thumbnail: Option<String>,
    pub filepath: Option<String>,
    #[serde(default)]
    pub browser: Option<String>,
    #[serde(default)]
    pub browser_cookie_file: Option<String>,
    #[serde(default)]
    pub downloaded_bytes: u64,
    #[serde(default)]
    pub total_bytes: u64,
    #[serde(skip)]
    transfer_lanes: Option<u64>,
    #[serde(skip)]
    fragments: Option<FragmentProgress>,
    #[serde(default)]
    pub temp_filepath: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    direct_file_validator: Option<String>,
    #[serde(default)]
    pub aria2_gid: Option<String>,
    #[serde(default)]
    pub torrent_engine: TorrentEngine,
}

#[derive(Debug, Clone)]
pub enum GroupFolderTarget {
    Directory(PathBuf),
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PlaylistEntry {
    index: u32,
    title: String,
    url: String,
    use_playlist_item: bool,
    thumbnail: Option<String>,
    media_type: MediaType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FlatPlaylistInfo {
    title: String,
    url: String,
    entries: Vec<PlaylistEntry>,
}

#[derive(Debug, Clone, Default)]
struct TaskGroupMeta {
    group_id: Option<String>,
    group_title: Option<String>,
    group_url: Option<String>,
    group_dir: Option<String>,
    group_index: Option<u32>,
    group_count: Option<u32>,
}

struct QueuedYtdlpItem {
    url: String,
    title: Option<String>,
    thumbnail: Option<String>,
    browser: Option<String>,
    browser_cookie_file: Option<String>,
    format_id: String,
    task_type: TaskType,
    is_playlist: bool,
    playlist_index: Option<u32>,
    playlist_count: Option<u32>,
    group: TaskGroupMeta,
    download_path: String,
    filename_template: String,
    proxy: String,
    video_fragment_concurrency: u32,
    created_at: Option<u64>,
}

pub(crate) fn sort_tasks_newest_first(tasks: &mut [DownloadTask]) {
    tasks.sort_by(|left, right| {
        right
            .created_at
            .cmp(&left.created_at)
            .then_with(|| right.id.cmp(&left.id))
    });
}

fn unix_timestamp_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .try_into()
        .unwrap_or(u64::MAX)
}

struct LimiterState {
    active: usize,
    limit: usize,
}

struct DownloadLimiter {
    state: Mutex<LimiterState>,
    changed: watch::Sender<u64>,
}

impl DownloadLimiter {
    fn new(limit: u32) -> Self {
        let (changed, _) = watch::channel(0);
        Self {
            state: Mutex::new(LimiterState {
                active: 0,
                limit: normalize_limit(limit),
            }),
            changed,
        }
    }

    async fn set_limit(&self, limit: u32) {
        let mut state = self.state.lock().await;
        state.limit = normalize_limit(limit);
        drop(state);
        self.notify();
    }

    async fn acquire(&self, cancelled: &mut watch::Receiver<bool>) -> bool {
        let mut changed = self.changed.subscribe();

        loop {
            if *cancelled.borrow() {
                return false;
            }

            {
                let mut state = self.state.lock().await;
                if state.active < state.limit {
                    state.active += 1;
                    return true;
                }
            }

            tokio::select! {
                result = changed.changed() => {
                    if result.is_err() {
                        return false;
                    }
                }
                result = cancelled.changed() => {
                    if result.is_err() || *cancelled.borrow() {
                        return false;
                    }
                }
            }
        }
    }

    async fn release(&self) {
        let mut state = self.state.lock().await;
        state.active = state.active.saturating_sub(1);
        drop(state);
        self.notify();
    }

    fn notify(&self) {
        self.changed.send_modify(|generation| {
            *generation = generation.wrapping_add(1);
        });
    }
}

fn normalize_limit(limit: u32) -> usize {
    limit.clamp(1, 10) as usize
}

pub struct DownloadManager {
    pub tasks: Arc<Mutex<HashMap<String, DownloadTask>>>,
    active_processes: Arc<Mutex<HashMap<String, u32>>>,
    active_file_tasks: Arc<Mutex<HashSet<String>>>,
    active_parse: Arc<Mutex<Option<ActiveParse>>>,
    cancel_senders: Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
    limiter: Arc<DownloadLimiter>,
    ytdlp_gate: Arc<RwLock<()>>,
    aria2: Aria2Client,
    qbittorrent: QbittorrentClient,
    runtime: DownloadRuntime,
    history_path: PathBuf,
}

#[derive(Clone)]
struct DownloadRuntime {
    ytdlp_path: PathBuf,
    ytdlp_plugin_dir: Option<PathBuf>,
    ffmpeg_path: Option<PathBuf>,
    deno_path: Option<PathBuf>,
    douyin_cookie_gate: Arc<Mutex<()>>,
}

enum CookieSource<'a> {
    Browser(&'a str),
    File(&'a Path),
}

struct ActiveParse {
    request_id: String,
    pid: Option<u32>,
}

#[derive(Clone)]
struct DownloadJob {
    task_id: String,
    url: String,
    task_type: TaskType,
    format_id: String,
    is_playlist: bool,
    playlist_index: Option<u32>,
    video_fragment_concurrency: u32,
    download_path: String,
    filename_template: String,
    proxy: String,
    browser: Option<String>,
    browser_cookie_file: Option<String>,
}

struct DownloadOutcome {
    success: bool,
    cancelled: bool,
    error: Option<String>,
}

#[derive(Clone)]
struct DirectFileJob {
    task_id: String,
    url: String,
    filepath: PathBuf,
    temp_filepath: PathBuf,
    proxy: String,
    validator: Option<String>,
    max_connections: u32,
}

enum DirectFileOutcome {
    Completed,
    Interrupted,
    Failed(String),
}

struct ResolvedDownloadSource {
    url: String,
    format_selector: String,
    metadata_title: Option<String>,
    metadata_id: Option<String>,
}

fn append_js_runtime_args(args: &mut Vec<String>, deno_path: Option<&Path>) {
    let Some(path) = deno_path else {
        return;
    };

    args.push("--js-runtimes".to_string());
    args.push(if path.components().count() > 1 {
        format!("deno:{}", path.to_string_lossy())
    } else {
        "deno".to_string()
    });
}

fn append_output_encoding_args(args: &mut Vec<String>) {
    args.push("--encoding".to_string());
    args.push("utf-8".to_string());
}

fn append_plugin_args(args: &mut Vec<String>, plugin_dir: Option<&Path>) {
    let Some(plugin_dir) = plugin_dir else {
        return;
    };

    args.push("--plugin-dirs".to_string());
    args.push(plugin_dir.to_string_lossy().to_string());
}

fn instagram_carousel_index(value: &str) -> Option<u32> {
    let parsed = url::Url::parse(value).ok()?;
    let host = parsed.host_str()?;
    if host != "instagram.com" && !host.ends_with(".instagram.com") {
        return None;
    }
    if !parsed.path_segments()?.any(|segment| segment == "p") {
        return None;
    }

    parsed
        .query_pairs()
        .find(|(key, _)| key == "img_index")
        .and_then(|(_, value)| value.parse::<u32>().ok())
        .filter(|index| *index > 0)
}

fn twitter_photo_index(value: &str) -> Option<u32> {
    let parsed = url::Url::parse(value).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    let is_twitter_host = host == "x.com"
        || host.ends_with(".x.com")
        || host == "twitter.com"
        || host.ends_with(".twitter.com");
    if !is_twitter_host {
        return None;
    }

    let segments: Vec<&str> = parsed.path_segments()?.collect();
    let status_pos = segments
        .iter()
        .position(|segment| matches!(*segment, "status" | "statuses"))?;
    let tweet_id = segments.get(status_pos + 1)?;
    if tweet_id.is_empty() || !tweet_id.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if segments.get(status_pos + 2).copied() != Some("photo") {
        return None;
    }

    segments
        .get(status_pos + 3)?
        .parse::<u32>()
        .ok()
        .filter(|index| *index > 0)
}

fn carousel_item_index(value: &str) -> Option<u32> {
    instagram_carousel_index(value).or_else(|| twitter_photo_index(value))
}

fn append_parse_item_args(args: &mut Vec<String>, url: &str) {
    if let Some(index) = carousel_item_index(url) {
        args.push("--playlist-items".to_string());
        args.push(index.to_string());
    } else {
        args.push("--playlist-end".to_string());
        args.push("1".to_string());
    }
}

fn append_download_item_args(args: &mut Vec<String>, playlist_index: Option<u32>) {
    let Some(index) = playlist_index else {
        return;
    };

    args.push("--playlist-items".to_string());
    args.push(index.to_string());
}

fn append_cookie_args(args: &mut Vec<String>, source: Option<CookieSource<'_>>) {
    match source {
        Some(CookieSource::Browser(browser)) => {
            args.push("--cookies-from-browser".to_string());
            args.push(browser.to_string());
        }
        Some(CookieSource::File(path)) => {
            args.push("--cookies".to_string());
            args.push(path.to_string_lossy().to_string());
        }
        None => {}
    }
}

impl DownloadManager {
    pub fn new() -> Self {
        Self::with_history_path(task_history_path())
    }

    fn with_history_path(history_path: PathBuf) -> Self {
        let initial_limit = crate::config::AppConfig::load().max_concurrent;
        let tasks = load_tasks_from_path(&history_path);
        if !tasks.is_empty() {
            let _ = persist_tasks_to_path(&history_path, &tasks);
        }

        Self {
            tasks: Arc::new(Mutex::new(tasks)),
            active_processes: Arc::new(Mutex::new(HashMap::new())),
            active_file_tasks: Arc::new(Mutex::new(HashSet::new())),
            active_parse: Arc::new(Mutex::new(None)),
            cancel_senders: Arc::new(Mutex::new(HashMap::new())),
            limiter: Arc::new(DownloadLimiter::new(initial_limit)),
            ytdlp_gate: Arc::new(RwLock::new(())),
            aria2: Aria2Client::new(crate::sidecar::find_aria2c()),
            qbittorrent: QbittorrentClient::new(crate::sidecar::find_qbittorrent()),
            runtime: DownloadRuntime {
                ytdlp_path: crate::sidecar::find_ytdlp(),
                ytdlp_plugin_dir: crate::sidecar::find_ytdlp_plugin_dir(),
                ffmpeg_path: crate::sidecar::find_ffmpeg(),
                deno_path: crate::sidecar::find_deno(),
                douyin_cookie_gate: Arc::new(Mutex::new(())),
            },
            history_path,
        }
    }

    pub async fn set_max_concurrent(&self, limit: u32) {
        self.limiter.set_limit(limit).await;
    }

    pub async fn shutdown(&self) {
        self.cancel_parse(None).await;

        let cancel_senders = {
            let mut senders = self.cancel_senders.lock().await;
            senders
                .drain()
                .map(|(_, sender)| sender)
                .collect::<Vec<_>>()
        };
        for sender in cancel_senders {
            let _ = sender.send(true);
        }

        for pid in take_active_process_ids(&self.active_processes).await {
            let _ = terminate_process_tree(pid).await;
        }
        let _ = self.aria2.pause_all().await;
        self.aria2.shutdown().await;
        let _ = self.qbittorrent.pause_all().await;
        self.qbittorrent.shutdown().await;

        let mut tasks = self.tasks.lock().await;
        for task in tasks.values_mut() {
            if matches!(
                task.status,
                TaskStatus::Pending | TaskStatus::Downloading | TaskStatus::Paused
            ) {
                task.status = if matches!(task.task_type, TaskType::File | TaskType::Torrent) {
                    TaskStatus::Paused
                } else {
                    TaskStatus::Cancelled
                };
                task.speed.clear();
                task.eta.clear();
            }
        }
        let _ = persist_tasks_to_path(&self.history_path, &tasks);
    }

    pub async fn update_ytdlp(&self) -> Result<String, String> {
        let _gate = self.ytdlp_gate.write().await;
        if !self.runtime.ytdlp_path.is_file() {
            return Err(
                "Managed yt-dlp is unavailable; prepare the bundled sidecars first".to_string(),
            );
        }
        if !crate::sidecar::is_self_updatable_ytdlp(&self.runtime.ytdlp_path) {
            return Err(
                "当前使用的是系统包管理器安装的 yt-dlp（如 Homebrew / pip），不支持应用内自更新；请通过包管理器更新，或重新安装内置独立引擎后重启应用。".to_string(),
            );
        }

        let staged =
            crate::sidecar::stage_file(&self.runtime.ytdlp_path, &self.runtime.ytdlp_path)?;
        let mut command = hidden_command(&staged);
        let configured_proxy = crate::config::AppConfig::load().proxy;
        if let Some(proxy) = crate::proxy::resolve_updater_proxy(&configured_proxy) {
            command.arg("--proxy").arg(proxy);
        }
        let output = command
            .arg("-U")
            .output()
            .await
            .map_err(|error| {
                let _ = std::fs::remove_file(&staged);
                format!("Failed to run yt-dlp updater: {error}")
            })?;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if output.status.success() {
            let version = crate::sidecar::ytdlp_version(&staged).ok_or_else(|| {
                let _ = std::fs::remove_file(&staged);
                "Updated yt-dlp failed its version check".to_string()
            })?;
            crate::sidecar::activate_staged_file(&staged, &self.runtime.ytdlp_path)?;
            Ok(if stdout.is_empty() { version } else { stdout })
        } else {
            let _ = std::fs::remove_file(&staged);
            Err(if stderr.is_empty() {
                "Failed to update yt-dlp".to_string()
            } else {
                stderr
            })
        }
    }

    pub async fn parse_url(
        &self,
        _app: &AppHandle,
        request_id: &str,
        url: &str,
        proxy: &str,
        browser: Option<&str>,
        cookie_file: Option<&Path>,
    ) -> Result<VideoInfo, String> {
        let url = normalize_media_url(url);
        validate_media_url(&url)?;
        if let Some(browser) = browser {
            validate_browser(browser)?;
        }
        let _gate = self.ytdlp_gate.read().await;

        if let Some(pid) = begin_parse_request(&self.active_parse, request_id).await {
            let _ = terminate_process_tree(pid).await;
        }

        let result = self
            .parse_url_for_request(Some(request_id), &url, proxy, browser, cookie_file)
            .await;
        finish_parse_request(&self.active_parse, request_id).await;
        result
    }

    pub async fn begin_quick_download(
        &self,
        app: &AppHandle,
        raw_url: &str,
        title_hint: Option<String>,
        config: &AppConfig,
    ) -> Result<(String, String), String> {
        config.validate()?;
        std::fs::create_dir_all(&config.download_path)
            .map_err(|error| format!("Failed to create download directory: {error}"))?;
        let url = normalize_media_url(raw_url);
        validate_media_url(&url)?;

        let task_id = uuid::Uuid::new_v4().to_string();
        let display_title = title_hint
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| url.clone());
        let task = DownloadTask {
            id: task_id.clone(),
            created_at: unix_timestamp_millis(),
            completed_at: None,
            url: url.clone(),
            task_type: TaskType::Video,
            title: display_title,
            format_id: config.default_format.clone(),
            is_playlist: false,
            playlist_index: None,
            playlist_count: None,
            group_id: None,
            group_title: None,
            group_url: None,
            group_dir: None,
            group_index: None,
            group_count: None,
            status: TaskStatus::Pending,
            progress: 0.0,
            speed: "解析中...".to_string(),
            eta: String::new(),
            error: None,
            thumbnail: None,
            filepath: None,
            browser: None,
            browser_cookie_file: None,
            downloaded_bytes: 0,
            total_bytes: 0,
            transfer_lanes: None,
            fragments: None,
            temp_filepath: None,
            direct_file_validator: None,
            aria2_gid: None,
            torrent_engine: TorrentEngine::default(),
        };

        {
            let mut tasks = self.tasks.lock().await;
            tasks.insert(task_id.clone(), task.clone());
            let _ = persist_tasks_to_path(&self.history_path, &tasks);
        }
        let _ = app.emit("download-task-added", &task);
        Ok((task_id, url))
    }

    pub async fn finish_quick_download(
        &self,
        app: &AppHandle,
        placeholder_id: &str,
        url: &str,
        config: &AppConfig,
    ) {
        let selected_browser = (!config.preferred_browser.is_empty())
            .then_some(config.preferred_browser.as_str());

        let parsed = {
            let _gate = self.ytdlp_gate.read().await;
            self.parse_url_for_request(None, url, &config.proxy, selected_browser, None)
                .await
        };

        // Respect cancellation if the user cancelled while metadata was resolving.
        let still_pending = {
            let tasks = self.tasks.lock().await;
            tasks
                .get(placeholder_id)
                .is_some_and(|task| task.status == TaskStatus::Pending)
        };
        if !still_pending {
            return;
        }

        match parsed {
            Ok(info) => {
                let enqueue_result: Result<(), String> = if info.media_type == MediaType::Image {
                    let count = info.playlist_count.unwrap_or(1).max(1);
                    let current = info.current_index.unwrap_or(1).clamp(1, count);
                    self.start_image_download(
                        app,
                        &info.webpage_url,
                        Some(info.title.clone()),
                        info.thumbnail.clone(),
                        info.browser_used.clone(),
                        info.browser_cookie_file.clone(),
                        current,
                        count,
                        true,
                        &config.download_path,
                        &config.filename_template,
                        &config.proxy,
                        config.max_concurrent,
                        config.video_fragment_concurrency,
                    )
                    .await
                    .map(|_| ())
                } else if info.is_playlist
                    && info.playlist_count.unwrap_or(1) > 1
                    && !is_youtube_single_watch_url(url)
                {
                    let format_id =
                        effective_quick_format(&config.default_format, info.ffmpeg_available);
                    let target_url = info.playlist_url.as_deref().unwrap_or(&info.webpage_url);
                    self.start_batch_download(
                        app,
                        target_url,
                        info.playlist_title.clone().or_else(|| Some(info.title.clone())),
                        info.thumbnail.clone(),
                        info.browser_used.clone(),
                        info.browser_cookie_file.clone(),
                        &format_id,
                        info.playlist_count,
                        config,
                    )
                    .await
                    .map(|_| ())
                } else {
                    let format_id =
                        effective_quick_format(&config.default_format, info.ffmpeg_available);
                    self.start_download(
                        app,
                        &info.webpage_url,
                        Some(info.title.clone()),
                        info.thumbnail.clone(),
                        info.browser_used.clone(),
                        info.browser_cookie_file.clone(),
                        &format_id,
                        false,
                        config,
                    )
                    .await
                    .map(|_| ())
                };

                match enqueue_result {
                    Ok(()) => {
                        let removed = {
                            let mut tasks = self.tasks.lock().await;
                            let removed = tasks.remove(placeholder_id).is_some();
                            if removed {
                                let _ = persist_tasks_to_path(&self.history_path, &tasks);
                            }
                            removed
                        };
                        if removed {
                            let _ = app.emit("download-task-removed", placeholder_id);
                        }
                    }
                    Err(error) => {
                        self.mark_quick_placeholder_failed(app, placeholder_id, error)
                            .await;
                    }
                }
            }
            Err(error) => {
                self.mark_quick_placeholder_failed(app, placeholder_id, error)
                    .await;
            }
        }
    }

    async fn mark_quick_placeholder_failed(
        &self,
        app: &AppHandle,
        placeholder_id: &str,
        error: String,
    ) {
        let updated = {
            let mut tasks = self.tasks.lock().await;
            if let Some(task) = tasks.get_mut(placeholder_id) {
                if task.status != TaskStatus::Pending {
                    return;
                }
                task.status = TaskStatus::Failed;
                task.speed.clear();
                task.eta.clear();
                task.error = Some(error);
                let _ = persist_tasks_to_path(&self.history_path, &tasks);
                true
            } else {
                false
            }
        };
        if updated {
            let _ = app.emit(
                "download-progress",
                DownloadProgress {
                    task_id: placeholder_id.to_string(),
                    percent: 0.0,
                    speed: String::new(),
                    eta: String::new(),
                    downloaded_bytes: 0,
                    total_bytes: 0,
                    transfer_lanes: None,
                    fragments: None,
                    status: TaskStatus::Failed,
                    filepath: None,
                },
            );
        }
    }

    async fn parse_url_for_request(
        &self,
        request_id: Option<&str>,
        url: &str,
        proxy: &str,
        browser: Option<&str>,
        cookie_file: Option<&Path>,
    ) -> Result<VideoInfo, String> {
        if crate::zhihu::is_answer_url(url) {
            let answer =
                crate::zhihu::resolve_answer(self.runtime.deno_path.as_deref(), url, proxy).await?;
            return Ok(video_info_from_zhihu(
                answer,
                url,
                self.runtime.ffmpeg_path.is_some(),
            ));
        }

        let initial_douyin_cookie_path = if crate::douyin_cookies::is_douyin_url(url) {
            crate::douyin_cookies::ensure_cookie_file(
                url,
                proxy,
                self.runtime.deno_path.as_deref(),
                &self.runtime.douyin_cookie_gate,
                false,
            )
            .await
            .ok()
        } else {
            None
        };
        let browser_cookie_path = cookie_file
            .map(Path::to_path_buf)
            .or_else(|| crate::browser_cookies::existing_cookie_file_for_browser(url, browser));
        let initial_cookie_source = browser_cookie_path
            .as_deref()
            .map(CookieSource::File)
            .or_else(|| {
                initial_douyin_cookie_path
                    .as_deref()
                    .map(CookieSource::File)
            });
        let mut output = self
            .video_info_output(request_id, url, proxy, initial_cookie_source)
            .await?;
        let mut browser_used = None;
        let mut browser_cookie_file = browser_cookie_path
            .as_deref()
            .map(|path| path.to_string_lossy().to_string());
        if !output.status.success()
            && cookie_file.is_none()
            && browser_cookie_path.is_some()
            && crate::browser_cookies::CookieSite::from_url(url)
                == Some(crate::browser_cookies::CookieSite::YouTube)
            && String::from_utf8_lossy(&output.stderr)
                .to_ascii_lowercase()
                .contains("the page needs to be reloaded")
        {
            let anonymous = self.video_info_output(request_id, url, proxy, None).await?;
            if anonymous.status.success() {
                output = anonymous;
                // Download with the same session choice that produced the formats.
                browser_cookie_file = None;
            }
        }
        if !output.status.success()
            && crate::douyin_cookies::is_douyin_url(url)
            && is_fresh_cookie_error(&String::from_utf8_lossy(&output.stderr))
        {
            if let Ok(cookie_path) = crate::douyin_cookies::ensure_cookie_file(
                url,
                proxy,
                self.runtime.deno_path.as_deref(),
                &self.runtime.douyin_cookie_gate,
                true,
            )
            .await
            {
                output = self
                    .video_info_output(
                        request_id,
                        url,
                        proxy,
                        Some(CookieSource::File(&cookie_path)),
                    )
                    .await?;
            }
        }
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if crate::douyin_cookies::is_douyin_url(url) && is_fresh_cookie_error(&stderr) {
                return Err(format!(
                    "{}Unable to create an anonymous Douyin session",
                    DOUYIN_SESSION_ERROR_MARKER
                ));
            }
            if let Some(error) = classify_media_access_error(&stderr) {
                if error.starts_with(DRM_PROTECTED_MARKER) {
                    return Err(error);
                }
                if browser_cookie_path.is_some() {
                    return Err(error);
                }
                let Some(browser) = browser else {
                    return Err(error);
                };
                output = self
                    .video_info_output(request_id, url, proxy, Some(CookieSource::Browser(browser)))
                    .await?;
                browser_used = Some(browser.to_string());
            }
        }

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if let Some(error) = classify_media_access_error(&stderr) {
                return Err(error);
            }
            return Err(format!(
                "yt-dlp error: {}",
                if stderr.trim().is_empty() {
                    "URL may be invalid or unsupported"
                } else {
                    stderr.trim()
                }
            ));
        }

        if output.stdout.is_empty() {
            return Err("No output from yt-dlp. The URL may be invalid.".to_string());
        }

        let json: serde_json::Value = serde_json::from_slice(&output.stdout)
            .map_err(|e| format!("Failed to parse yt-dlp output: {}", e))?;
        if json.get("is_drm").and_then(|value| value.as_bool()) == Some(true) {
            return Err(format!(
                "{}This media is protected by DRM and cannot be downloaded",
                DRM_PROTECTED_MARKER
            ));
        }

        Ok(parse_video_info(
            &json,
            url,
            self.runtime.ffmpeg_path.is_some(),
            browser_used,
            browser_cookie_file,
        ))
    }

    async fn video_info_output(
        &self,
        request_id: Option<&str>,
        url: &str,
        proxy: &str,
        cookie_source: Option<CookieSource<'_>>,
    ) -> Result<std::process::Output, String> {
        let mut args = vec![
            "--dump-single-json".to_string(),
            "--no-download".to_string(),
            "--no-warnings".to_string(),
            "-f".to_string(),
            "image/bv*+ba/b".to_string(),
        ];
        append_parse_item_args(&mut args, url);
        append_output_encoding_args(&mut args);
        append_plugin_args(&mut args, self.runtime.ytdlp_plugin_dir.as_deref());
        if !proxy.is_empty() {
            args.push("--proxy".to_string());
            args.push(proxy.to_string());
        }
        append_js_runtime_args(&mut args, self.runtime.deno_path.as_deref());
        append_cookie_args(&mut args, cookie_source);
        args.push("--".to_string());
        args.push(url.to_string());

        let child = if let Some(request_id) = request_id {
            let mut active_parse = self.active_parse.lock().await;
            let Some(active) = active_parse
                .as_mut()
                .filter(|active| active.request_id == request_id)
            else {
                return Err("Parse request was cancelled".to_string());
            };

            let child = hidden_command(&self.runtime.ytdlp_path)
                .args(&args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|error| {
                    format!(
                        "Failed to run yt-dlp ({}): {}",
                        self.runtime.ytdlp_path.display(),
                        error
                    )
                })?;
            active.pid = child.id();
            child
        } else {
            hidden_command(&self.runtime.ytdlp_path)
                .args(&args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|error| {
                    format!(
                        "Failed to run yt-dlp ({}): {}",
                        self.runtime.ytdlp_path.display(),
                        error
                    )
                })?
        };

        let output = child.wait_with_output().await.map_err(|error| {
            format!(
                "Failed to wait for yt-dlp ({}): {}",
                self.runtime.ytdlp_path.display(),
                error
            )
        })?;
        if let Some(request_id) = request_id {
            clear_parse_process(&self.active_parse, request_id).await;
        }
        Ok(output)
    }

    pub async fn cancel_parse(&self, request_id: Option<&str>) {
        let pid = {
            let mut active_parse = self.active_parse.lock().await;
            let matches_request = request_id.is_none_or(|request_id| {
                active_parse
                    .as_ref()
                    .is_some_and(|active| active.request_id == request_id)
            });
            matches_request
                .then(|| active_parse.take())
                .flatten()
                .and_then(|active| active.pid)
        };
        if let Some(pid) = pid {
            let _ = terminate_process_tree(pid).await;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn start_download(
        &self,
        app: &AppHandle,
        url: &str,
        title: Option<String>,
        thumbnail: Option<String>,
        browser: Option<String>,
        browser_cookie_file: Option<String>,
        format_id: &str,
        is_playlist: bool,
        config: &AppConfig,
    ) -> Result<String, String> {
        let mut ids = self
            .enqueue_ytdlp_batch(
                app,
                vec![QueuedYtdlpItem {
                    url: url.to_string(),
                    title,
                    thumbnail,
                    browser,
                    browser_cookie_file,
                    format_id: format_id.to_string(),
                    task_type: TaskType::Video,
                    is_playlist,
                    playlist_index: None,
                    playlist_count: None,
                    group: TaskGroupMeta::default(),
                    download_path: config.download_path.clone(),
                    filename_template: config.filename_template.clone(),
                    proxy: config.proxy.clone(),
                    video_fragment_concurrency: config.video_fragment_concurrency,
                    created_at: None,
                }],
                config.max_concurrent,
            )
            .await?;
        ids.pop()
            .ok_or_else(|| "Download task was not created".to_string())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn start_batch_download(
        &self,
        app: &AppHandle,
        url: &str,
        title: Option<String>,
        thumbnail: Option<String>,
        browser: Option<String>,
        browser_cookie_file: Option<String>,
        format_id: &str,
        playlist_count: Option<u32>,
        config: &AppConfig,
    ) -> Result<Vec<String>, String> {
        let url = normalize_media_url(url);
        validate_media_url(&url)?;
        if let Some(browser) = browser.as_deref() {
            validate_browser(browser)?;
        }
        if format_requires_ffmpeg(format_id) && self.runtime.ffmpeg_path.is_none() {
            return Err(
                "FFmpeg was not found. Install FFmpeg before using merged formats.".to_string(),
            );
        }

        let fallback_title = title
            .as_deref()
            .map(clean_group_title)
            .filter(|value| !value.is_empty())
            .unwrap_or(&url)
            .to_string();

        let flat_playlist = self
            .fetch_flat_playlist(
                &url,
                &config.proxy,
                browser.as_deref(),
                browser_cookie_file.as_deref(),
                Some(&fallback_title),
                thumbnail.as_deref(),
            )
            .await;

        let (group_title, group_url, entries) = match flat_playlist {
            Ok(info) if !info.entries.is_empty() => (info.title, info.url, info.entries),
            Ok(_) | Err(_) if playlist_count.is_some_and(|count| count > 1) => {
                let count = playlist_count.unwrap_or(1);
                let entries = (1..=count)
                    .map(|index| PlaylistEntry {
                        index,
                        title: format!("{fallback_title} ({index}/{count})"),
                        url: url.clone(),
                        use_playlist_item: true,
                        thumbnail: thumbnail.clone(),
                        media_type: MediaType::Video,
                    })
                    .collect();
                (fallback_title.clone(), url.clone(), entries)
            }
            Ok(_) => {
                let id = self
                    .start_download(
                        app,
                        &url,
                        Some(fallback_title),
                        thumbnail,
                        browser,
                        browser_cookie_file,
                        format_id,
                        true,
                        config,
                    )
                    .await?;
                return Ok(vec![id]);
            }
            Err(error) => return Err(error),
        };

        if entries.len() == 1 {
            let entry = entries.into_iter().next().unwrap();
            let is_image = entry.media_type == MediaType::Image;
            let item_format = if is_image {
                "image".to_string()
            } else {
                format_id.to_string()
            };
            let task_type = if is_image {
                TaskType::Image
            } else {
                TaskType::Video
            };
            return self
                .enqueue_ytdlp_batch(
                    app,
                    vec![QueuedYtdlpItem {
                        url: entry.url,
                        title: Some(entry.title),
                        thumbnail: entry.thumbnail.or(thumbnail),
                        browser,
                        browser_cookie_file,
                        format_id: item_format,
                        task_type,
                        is_playlist: entry.use_playlist_item,
                        playlist_index: entry.use_playlist_item.then_some(entry.index),
                        playlist_count: entry.use_playlist_item.then_some(1),
                        group: TaskGroupMeta::default(),
                        download_path: config.download_path.clone(),
                        filename_template: config.filename_template.clone(),
                        proxy: config.proxy.clone(),
                        video_fragment_concurrency: if is_image {
                            1
                        } else {
                            config.video_fragment_concurrency
                        },
                        created_at: None,
                    }],
                    config.max_concurrent,
                )
                .await;
        }

        let group_dir = allocate_group_directory(&config.download_path, &group_title)?;
        let group_dir_str = group_dir.to_string_lossy().to_string();
        let group_id = uuid::Uuid::new_v4().to_string();
        let total = entries.len() as u32;
        let created_at = unix_timestamp_millis();

        let items = entries
            .into_iter()
            .enumerate()
            .map(|(pos, entry)| {
                let group_index = (pos + 1) as u32;
                let is_image = entry.media_type == MediaType::Image;
                let task_type = if is_image {
                    TaskType::Image
                } else {
                    TaskType::Video
                };
                let item_format_id = if is_image {
                    "image".to_string()
                } else {
                    format_id.to_string()
                };
                let item_filename_template = if is_image {
                    image_filename_template(&config.filename_template, group_index, total)
                } else {
                    grouped_video_filename_template(&config.filename_template, group_index, total)
                };
                let item_title = if entry.title == group_title {
                    if is_image {
                        format!("{group_title} (图片 {group_index}/{total})")
                    } else {
                        format!("{group_title} ({group_index}/{total})")
                    }
                } else {
                    entry.title
                };
                QueuedYtdlpItem {
                    url: entry.url,
                    title: Some(item_title),
                    thumbnail: entry.thumbnail.or_else(|| thumbnail.clone()),
                    browser: browser.clone(),
                    browser_cookie_file: browser_cookie_file.clone(),
                    format_id: item_format_id,
                    task_type,
                    is_playlist: entry.use_playlist_item,
                    playlist_index: entry.use_playlist_item.then_some(entry.index),
                    playlist_count: entry.use_playlist_item.then_some(total),
                    group: TaskGroupMeta {
                        group_id: Some(group_id.clone()),
                        group_title: Some(group_title.clone()),
                        group_url: Some(group_url.clone()),
                        group_dir: Some(group_dir_str.clone()),
                        group_index: Some(group_index),
                        group_count: Some(total),
                    },
                    download_path: group_dir_str.clone(),
                    filename_template: item_filename_template,
                    proxy: config.proxy.clone(),
                    video_fragment_concurrency: if is_image {
                        1
                    } else {
                        config.video_fragment_concurrency
                    },
                    created_at: Some(created_at),
                }
            })
            .collect();

        self.enqueue_ytdlp_batch(app, items, config.max_concurrent)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn start_image_download(
        &self,
        app: &AppHandle,
        url: &str,
        title: Option<String>,
        thumbnail: Option<String>,
        browser: Option<String>,
        browser_cookie_file: Option<String>,
        current_index: u32,
        playlist_count: u32,
        all: bool,
        download_path: &str,
        filename_template: &str,
        proxy: &str,
        max_concurrent: u32,
        video_fragment_concurrency: u32,
    ) -> Result<Vec<String>, String> {
        let playlist_count = playlist_count.max(1);
        let current_index = current_index.clamp(1, playlist_count);
        let base_title = title
            .filter(|value| !value.trim().is_empty())
            .map(|value| image_base_title(&value).to_string())
            .unwrap_or_else(|| url.to_string());

        if !all || playlist_count <= 1 {
            let item_title = if playlist_count > 1 {
                format!("{base_title} (图片 {current_index}/{playlist_count})")
            } else {
                base_title.clone()
            };
            let item_filename_template =
                image_filename_template(filename_template, current_index, playlist_count);
            return self
                .enqueue_ytdlp_batch(
                    app,
                    vec![QueuedYtdlpItem {
                        url: url.to_string(),
                        title: Some(item_title),
                        thumbnail,
                        browser,
                        browser_cookie_file,
                        format_id: "image".to_string(),
                        task_type: TaskType::Image,
                        is_playlist: false,
                        playlist_index: Some(current_index),
                        playlist_count: Some(playlist_count),
                        group: TaskGroupMeta::default(),
                        download_path: download_path.to_string(),
                        filename_template: item_filename_template,
                        proxy: proxy.to_string(),
                        video_fragment_concurrency: 1,
                        created_at: None,
                    }],
                    max_concurrent,
                )
                .await;
        }

        let normalized_url = normalize_media_url(url);
        let flat_playlist = self
            .fetch_flat_playlist(
                &normalized_url,
                proxy,
                browser.as_deref(),
                browser_cookie_file.as_deref(),
                Some(&base_title),
                thumbnail.as_deref(),
            )
            .await
            .ok()
            .filter(|info| info.entries.len() > 1);

        let (group_title, group_url, entries) = match flat_playlist {
            Some(info) => (info.title, info.url, info.entries),
            None => {
                let entries = (1..=playlist_count)
                    .map(|index| PlaylistEntry {
                        index,
                        title: format!("{base_title} (图片 {index}/{playlist_count})"),
                        url: normalized_url.clone(),
                        use_playlist_item: true,
                        thumbnail: thumbnail.clone(),
                        media_type: MediaType::Image,
                    })
                    .collect();
                (base_title.clone(), normalized_url.clone(), entries)
            }
        };

        let group_dir = allocate_group_directory(download_path, &group_title)?;
        let group_dir_str = group_dir.to_string_lossy().to_string();
        let group_id = uuid::Uuid::new_v4().to_string();
        let total = entries.len() as u32;
        let created_at = unix_timestamp_millis();

        let items = entries
            .into_iter()
            .enumerate()
            .map(|(pos, entry)| {
                let group_index = (pos + 1) as u32;
                let is_image = entry.media_type == MediaType::Image;
                let task_type = if is_image {
                    TaskType::Image
                } else {
                    TaskType::Video
                };
                let item_format_id = if is_image {
                    "image".to_string()
                } else {
                    "best".to_string()
                };
                let item_filename_template = if is_image {
                    image_filename_template(filename_template, group_index, total)
                } else {
                    grouped_video_filename_template(filename_template, group_index, total)
                };
                let item_title = if entry.title == group_title {
                    if is_image {
                        format!("{group_title} (图片 {group_index}/{total})")
                    } else {
                        format!("{group_title} ({group_index}/{total})")
                    }
                } else {
                    entry.title
                };
                QueuedYtdlpItem {
                    url: entry.url,
                    title: Some(item_title),
                    thumbnail: entry.thumbnail.or_else(|| thumbnail.clone()),
                    browser: browser.clone(),
                    browser_cookie_file: browser_cookie_file.clone(),
                    format_id: item_format_id,
                    task_type,
                    is_playlist: entry.use_playlist_item,
                    playlist_index: entry.use_playlist_item.then_some(entry.index),
                    playlist_count: entry.use_playlist_item.then_some(total),
                    group: TaskGroupMeta {
                        group_id: Some(group_id.clone()),
                        group_title: Some(group_title.clone()),
                        group_url: Some(group_url.clone()),
                        group_dir: Some(group_dir_str.clone()),
                        group_index: Some(group_index),
                        group_count: Some(total),
                    },
                    download_path: group_dir_str.clone(),
                    filename_template: item_filename_template,
                    proxy: proxy.to_string(),
                    video_fragment_concurrency: if is_image {
                        1
                    } else {
                        video_fragment_concurrency
                    },
                    created_at: Some(created_at),
                }
            })
            .collect();

        self.enqueue_ytdlp_batch(app, items, max_concurrent).await
    }

    pub async fn retry_media_task(
        &self,
        app: &AppHandle,
        original_task: DownloadTask,
        config: &AppConfig,
    ) -> Result<String, String> {
        let target_dir = match original_task.group_dir.as_deref() {
            Some(dir) if !dir.trim().is_empty() => {
                std::fs::create_dir_all(dir)
                    .map_err(|error| format!("Failed to create download directory: {error}"))?;
                dir.to_string()
            }
            _ => config.download_path.clone(),
        };
        let is_image = original_task.task_type == TaskType::Image;
        let filename_template = if is_image {
            image_filename_template(
                &config.filename_template,
                original_task
                    .group_index
                    .or(original_task.playlist_index)
                    .unwrap_or(1),
                original_task
                    .group_count
                    .or(original_task.playlist_count)
                    .unwrap_or(1),
            )
        } else if original_task.group_id.is_some() {
            grouped_video_filename_template(
                &config.filename_template,
                original_task
                    .group_index
                    .or(original_task.playlist_index)
                    .unwrap_or(1),
                original_task
                    .group_count
                    .or(original_task.playlist_count)
                    .unwrap_or(1),
            )
        } else {
            config.filename_template.clone()
        };
        let created_at = original_task.group_id.as_ref().map(|_| original_task.created_at);
        let group = TaskGroupMeta {
            group_id: original_task.group_id,
            group_title: original_task.group_title,
            group_url: original_task.group_url,
            group_dir: original_task.group_dir,
            group_index: original_task.group_index,
            group_count: original_task.group_count,
        };

        let mut ids = self
            .enqueue_ytdlp_batch(
                app,
                vec![QueuedYtdlpItem {
                    url: original_task.url,
                    title: Some(original_task.title),
                    thumbnail: original_task.thumbnail,
                    browser: original_task.browser,
                    browser_cookie_file: original_task.browser_cookie_file,
                    format_id: original_task.format_id,
                    task_type: original_task.task_type,
                    is_playlist: original_task.is_playlist,
                    playlist_index: original_task.playlist_index,
                    playlist_count: original_task.playlist_count,
                    group,
                    download_path: target_dir,
                    filename_template,
                    proxy: config.proxy.clone(),
                    video_fragment_concurrency: if is_image {
                        1
                    } else {
                        config.video_fragment_concurrency
                    },
                    created_at,
                }],
                config.max_concurrent,
            )
            .await?;
        ids.pop()
            .ok_or_else(|| "Download task was not created".to_string())
    }

    async fn fetch_flat_playlist(
        &self,
        url: &str,
        proxy: &str,
        browser: Option<&str>,
        browser_cookie_file: Option<&str>,
        fallback_title: Option<&str>,
        fallback_thumbnail: Option<&str>,
    ) -> Result<FlatPlaylistInfo, String> {
        let _gate = self.ytdlp_gate.read().await;
        let douyin_cookie_path = if crate::douyin_cookies::is_douyin_url(url) {
            crate::douyin_cookies::ensure_cookie_file(
                url,
                proxy,
                self.runtime.deno_path.as_deref(),
                &self.runtime.douyin_cookie_gate,
                false,
            )
            .await
            .ok()
        } else {
            None
        };

        let mut args = vec![
            "--dump-single-json".to_string(),
            "--flat-playlist".to_string(),
            "--no-download".to_string(),
            "--no-warnings".to_string(),
            "--yes-playlist".to_string(),
            "-f".to_string(),
            "image/bv*+ba/b".to_string(),
        ];
        append_output_encoding_args(&mut args);
        append_plugin_args(&mut args, self.runtime.ytdlp_plugin_dir.as_deref());
        if !proxy.is_empty() {
            args.push("--proxy".to_string());
            args.push(proxy.to_string());
        }
        append_js_runtime_args(&mut args, self.runtime.deno_path.as_deref());
        if let Some(cookie_path) = douyin_cookie_path.as_deref() {
            append_cookie_args(&mut args, Some(CookieSource::File(cookie_path)));
        } else if let Some(cookie_path) = browser_cookie_file
            .map(PathBuf::from)
            .filter(|path| path.is_file())
        {
            append_cookie_args(&mut args, Some(CookieSource::File(&cookie_path)));
        } else if let Some(browser) = browser {
            append_cookie_args(&mut args, Some(CookieSource::Browser(browser)));
        }
        args.push("--".to_string());
        args.push(url.to_string());

        let output = hidden_command(&self.runtime.ytdlp_path)
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|error| format!("Failed to fetch playlist entries: {error}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if let Some(error) = classify_media_access_error(&stderr) {
                return Err(error);
            }
            return Err(format!(
                "Failed to fetch playlist entries: {}",
                if stderr.trim().is_empty() {
                    "yt-dlp exited with an error"
                } else {
                    stderr.trim()
                }
            ));
        }

        if output.stdout.is_empty() {
            return Err("No playlist metadata returned by yt-dlp".to_string());
        }

        let json: serde_json::Value = serde_json::from_slice(&output.stdout)
            .map_err(|error| format!("Failed to parse playlist metadata: {error}"))?;

        Ok(parse_flat_playlist_entries(
            &json,
            url,
            fallback_title,
            fallback_thumbnail,
        ))
    }

    async fn enqueue_ytdlp_batch(
        &self,
        app: &AppHandle,
        items: Vec<QueuedYtdlpItem>,
        max_concurrent: u32,
    ) -> Result<Vec<String>, String> {
        if items.is_empty() {
            return Ok(Vec::new());
        }

        let mut prepared = Vec::with_capacity(items.len());
        for item in items {
            let url = normalize_media_url(&item.url);
            validate_media_url(&url)?;
            if let Some(browser) = item.browser.as_deref() {
                validate_browser(browser)?;
            }
            if format_requires_ffmpeg(&item.format_id) && self.runtime.ffmpeg_path.is_none() {
                return Err(
                    "FFmpeg was not found. Install FFmpeg before using merged formats.".to_string(),
                );
            }

            let task_id = uuid::Uuid::new_v4().to_string();
            let task = DownloadTask {
                id: task_id.clone(),
                created_at: item.created_at.unwrap_or_else(unix_timestamp_millis),
                completed_at: None,
                url: url.clone(),
                task_type: item.task_type.clone(),
                title: item
                    .title
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or_else(|| url.clone()),
                format_id: item.format_id.clone(),
                is_playlist: item.is_playlist,
                playlist_index: item.playlist_index,
                playlist_count: item.playlist_count,
                group_id: item.group.group_id,
                group_title: item.group.group_title,
                group_url: item.group.group_url,
                group_dir: item.group.group_dir,
                group_index: item.group.group_index,
                group_count: item.group.group_count,
                status: TaskStatus::Pending,
                progress: 0.0,
                speed: String::new(),
                eta: String::new(),
                error: None,
                thumbnail: item.thumbnail,
                filepath: None,
                browser: item.browser.clone(),
                browser_cookie_file: item.browser_cookie_file.clone(),
                downloaded_bytes: 0,
                total_bytes: 0,
                transfer_lanes: None,
                fragments: None,
                temp_filepath: None,
                direct_file_validator: None,
                aria2_gid: None,
                torrent_engine: TorrentEngine::Aria2,
            };

            let job = DownloadJob {
                task_id: task_id.clone(),
                url,
                task_type: item.task_type,
                format_id: item.format_id,
                is_playlist: item.is_playlist,
                playlist_index: item.playlist_index,
                video_fragment_concurrency: item.video_fragment_concurrency,
                download_path: item.download_path,
                filename_template: item.filename_template,
                proxy: item.proxy,
                browser: item.browser,
                browser_cookie_file: item.browser_cookie_file,
            };
            prepared.push((task_id, task, job));
        }

        self.limiter.set_limit(max_concurrent).await;

        {
            let mut tasks = self.tasks.lock().await;
            for (task_id, task, _) in &prepared {
                tasks.insert(task_id.clone(), task.clone());
            }
            if let Err(error) = persist_tasks_to_path(&self.history_path, &tasks) {
                for (task_id, _, _) in &prepared {
                    tasks.remove(task_id);
                }
                return Err(error);
            }
        }

        let mut task_ids = Vec::with_capacity(prepared.len());
        {
            let mut senders = self.cancel_senders.lock().await;
            for (task_id, task, job) in prepared {
                let (cancel_sender, cancel_receiver) = watch::channel(false);
                senders.insert(task_id.clone(), cancel_sender);
                let _ = app.emit("download-task-added", task);
                tauri::async_runtime::spawn(run_download(
                    app.clone(),
                    self.tasks.clone(),
                    self.active_processes.clone(),
                    self.cancel_senders.clone(),
                    self.limiter.clone(),
                    self.ytdlp_gate.clone(),
                    self.runtime.clone(),
                    self.history_path.clone(),
                    job,
                    cancel_receiver,
                ));
                task_ids.push(task_id);
            }
        }

        Ok(task_ids)
    }

    pub async fn start_file_download(
        &self,
        app: &AppHandle,
        url: &str,
        filename: Option<String>,
        download_path: &str,
        proxy: &str,
        max_concurrent: u32,
        file_download_concurrency: u32,
    ) -> Result<String, String> {
        validate_direct_file_url(url)?;
        self.limiter.set_limit(max_concurrent).await;

        let filename = filename
            .as_deref()
            .map(sanitize_filename)
            .filter(|filename| !filename.is_empty())
            .unwrap_or_else(|| filename_from_url(url));
        let mut tasks = self.tasks.lock().await;
        let (filepath, temp_filepath) =
            allocate_direct_file_paths(download_path, &filename, &tasks)?;
        let task_id = uuid::Uuid::new_v4().to_string();
        let task = DownloadTask {
            id: task_id.clone(),
            created_at: unix_timestamp_millis(),
            completed_at: None,
            url: url.to_string(),
            task_type: TaskType::File,
            title: filename,
            format_id: "direct".to_string(),
            is_playlist: false,
            playlist_index: None,
            playlist_count: None,
            group_id: None,
            group_title: None,
            group_url: None,
            group_dir: None,
            group_index: None,
            group_count: None,
            status: TaskStatus::Pending,
            progress: 0.0,
            speed: String::new(),
            eta: String::new(),
            error: None,
            thumbnail: None,
            filepath: Some(filepath.to_string_lossy().to_string()),
            browser: None,
            browser_cookie_file: None,
            downloaded_bytes: 0,
            total_bytes: 0,
            transfer_lanes: None,
            fragments: None,
            temp_filepath: Some(temp_filepath.to_string_lossy().to_string()),
            direct_file_validator: None,
            aria2_gid: None,
            torrent_engine: TorrentEngine::Aria2,
        };

        tasks.insert(task_id.clone(), task.clone());
        if let Err(error) = persist_tasks_to_path(&self.history_path, &tasks) {
            tasks.remove(&task_id);
            return Err(error);
        }
        drop(tasks);

        let job = DirectFileJob {
            task_id: task_id.clone(),
            url: url.to_string(),
            filepath,
            temp_filepath,
            proxy: proxy.to_string(),
            validator: None,
            max_connections: file_download_concurrency,
        };
        self.spawn_direct_file_download(app, job).await?;
        let _ = app.emit("download-task-added", task);
        Ok(task_id)
    }

    pub async fn start_direct_media_download(
        &self,
        app: &AppHandle,
        page_url: &str,
        title_hint: Option<String>,
        items: Vec<DirectMediaItem>,
        config: &AppConfig,
    ) -> Result<Vec<String>, String> {
        config.validate()?;
        std::fs::create_dir_all(&config.download_path)
            .map_err(|error| format!("Failed to create download directory: {error}"))?;
        let items = validate_direct_media_items(&items)?;
        self.limiter.set_limit(config.max_concurrent).await;

        let group_title = title_hint
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| page_url.to_string());
        let total = items.len() as u32;
        let is_group = total > 1;
        let (target_dir, group_id, group_dir_str) = if is_group {
            let group_dir = allocate_group_directory(&config.download_path, &group_title)?;
            let dir_str = group_dir.to_string_lossy().to_string();
            (dir_str.clone(), Some(uuid::Uuid::new_v4().to_string()), Some(dir_str))
        } else {
            (config.download_path.clone(), None, None)
        };

        let created_at_base = unix_timestamp_millis();
        let mut created_tasks = Vec::with_capacity(items.len());
        let mut jobs = Vec::with_capacity(items.len());
        let mut task_ids = Vec::with_capacity(items.len());

        {
            let mut tasks = self.tasks.lock().await;
            for (pos, item) in items.into_iter().enumerate() {
                let index = (pos + 1) as u32;
                let task_type = match item.media_type.as_deref() {
                    Some("gif") | Some("video") => TaskType::Video,
                    _ => TaskType::Image,
                };
                let filename = item
                    .filename
                    .as_deref()
                    .map(sanitize_filename)
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| filename_from_url(&item.url));
                let (filepath, temp_filepath) =
                    allocate_direct_file_paths(&target_dir, &filename, &tasks)?;
                let task_id = uuid::Uuid::new_v4().to_string();
                let display_title = if is_group {
                    let kind_label = if task_type == TaskType::Image {
                        "图片"
                    } else {
                        "GIF"
                    };
                    format!("{group_title} ({kind_label} {index}/{total})")
                } else {
                    group_title.clone()
                };
                let thumbnail = item
                    .thumbnail
                    .or_else(|| (task_type == TaskType::Image).then(|| item.url.clone()));

                let task = DownloadTask {
                    id: task_id.clone(),
                    created_at: created_at_base + pos as u64,
                    completed_at: None,
                    url: item.url.clone(),
                    task_type,
                    title: display_title,
                    format_id: "direct".to_string(),
                    is_playlist: false,
                    playlist_index: is_group.then_some(index),
                    playlist_count: is_group.then_some(total),
                    group_id: group_id.clone(),
                    group_title: is_group.then(|| group_title.clone()),
                    group_url: is_group.then(|| page_url.to_string()),
                    group_dir: group_dir_str.clone(),
                    group_index: is_group.then_some(index),
                    group_count: is_group.then_some(total),
                    status: TaskStatus::Pending,
                    progress: 0.0,
                    speed: String::new(),
                    eta: String::new(),
                    error: None,
                    thumbnail,
                    filepath: Some(filepath.to_string_lossy().to_string()),
                    browser: None,
                    browser_cookie_file: None,
                    downloaded_bytes: 0,
                    total_bytes: 0,
                    transfer_lanes: None,
                    fragments: None,
                    temp_filepath: Some(temp_filepath.to_string_lossy().to_string()),
                    direct_file_validator: None,
                    aria2_gid: None,
                    torrent_engine: TorrentEngine::default(),
                };
                tasks.insert(task_id.clone(), task.clone());
                created_tasks.push(task);
                task_ids.push(task_id.clone());
                jobs.push(DirectFileJob {
                    task_id,
                    url: item.url,
                    filepath,
                    temp_filepath,
                    proxy: config.proxy.clone(),
                    validator: None,
                    max_connections: 1,
                });
            }

            if let Err(error) = persist_tasks_to_path(&self.history_path, &tasks) {
                for task_id in &task_ids {
                    tasks.remove(task_id);
                }
                return Err(error);
            }
        }

        for (task, job) in created_tasks.into_iter().zip(jobs.into_iter()) {
            let _ = app.emit("download-task-added", &task);
            self.spawn_direct_file_download(app, job).await?;
        }

        Ok(task_ids)
    }

    pub async fn start_torrent_download(
        &self,
        app: &AppHandle,
        magnet: &str,
        download_path: &str,
        proxy: &str,
    ) -> Result<String, String> {
        validate_magnet_url(magnet)?;
        let task_id = uuid::Uuid::new_v4().to_string();
        let task = DownloadTask {
            id: task_id.clone(),
            created_at: unix_timestamp_millis(),
            completed_at: None,
            url: magnet.to_string(),
            task_type: TaskType::Torrent,
            title: "正在获取种子元数据".to_string(),
            format_id: "torrent".to_string(),
            is_playlist: false,
            playlist_index: None,
            playlist_count: None,
            group_id: None,
            group_title: None,
            group_url: None,
            group_dir: None,
            group_index: None,
            group_count: None,
            status: TaskStatus::Pending,
            progress: 0.0,
            speed: String::new(),
            eta: String::new(),
            error: None,
            thumbnail: None,
            filepath: None,
            browser: None,
            browser_cookie_file: None,
            downloaded_bytes: 0,
            total_bytes: 0,
            transfer_lanes: None,
            fragments: None,
            temp_filepath: None,
            direct_file_validator: None,
            aria2_gid: None,
            torrent_engine: TorrentEngine::Aria2,
        };
        {
            let mut tasks = self.tasks.lock().await;
            tasks.insert(task_id.clone(), task.clone());
            if let Err(error) = persist_tasks_to_path(&self.history_path, &tasks) {
                tasks.remove(&task_id);
                return Err(error);
            }
        }

        let (torrent_engine, gid) = match self.qbittorrent.add_magnet(magnet, download_path).await {
            Ok(hash) => (TorrentEngine::Qbittorrent, hash),
            Err(qbittorrent_error) => {
                match self.aria2.add_magnet(magnet, download_path, proxy).await {
                    Ok(gid) => (TorrentEngine::Aria2, gid),
                    Err(aria2_error) => {
                        let mut tasks = self.tasks.lock().await;
                        tasks.remove(&task_id);
                        let _ = persist_tasks_to_path(&self.history_path, &tasks);
                        return Err(format!(
                        "qBittorrent engine failed: {qbittorrent_error}; aria2 fallback failed: {aria2_error}"
                    ));
                    }
                }
            }
        };
        let added_task = {
            let mut tasks = self.tasks.lock().await;
            if let Some(task) = tasks.get_mut(&task_id) {
                task.aria2_gid = Some(gid.clone());
                task.torrent_engine = torrent_engine.clone();
            }
            persist_tasks_to_path(&self.history_path, &tasks)?;
            tasks
                .get(&task_id)
                .cloned()
                .ok_or_else(|| "Task was removed before it could start".to_string())?
        };
        let _ = app.emit("download-task-added", added_task);
        self.spawn_torrent_monitor(app, task_id.clone(), gid, torrent_engine)
            .await;
        Ok(task_id)
    }

    pub async fn pause_torrent_download(
        &self,
        app: &AppHandle,
        task_id: &str,
    ) -> Result<(), String> {
        let (torrent_engine, gid) = self.torrent_engine_and_gid(task_id).await?;
        match torrent_engine {
            TorrentEngine::Aria2 => self.aria2.pause(&gid).await?,
            TorrentEngine::Qbittorrent => self.qbittorrent.pause(&gid).await?,
        }
        self.set_torrent_status(app, task_id, TaskStatus::Paused, None)
            .await
    }

    pub async fn resume_torrent_download(
        &self,
        app: &AppHandle,
        task_id: &str,
        download_path: &str,
        proxy: &str,
    ) -> Result<(), String> {
        let (magnet, torrent_engine, gid) = {
            let tasks = self.tasks.lock().await;
            let task = tasks
                .get(task_id)
                .ok_or_else(|| "Task not found".to_string())?;
            if task.task_type != TaskType::Torrent {
                return Err("Only BitTorrent tasks can be resumed".to_string());
            }
            if matches!(task.status, TaskStatus::Pending | TaskStatus::Downloading) {
                return Err("Task is already downloading".to_string());
            }
            (
                task.url.clone(),
                task.torrent_engine.clone(),
                task.aria2_gid.clone(),
            )
        };

        let gid = match torrent_engine {
            TorrentEngine::Aria2 => match gid {
                Some(gid) if self.aria2.resume(&gid).await.is_ok() => gid,
                _ => self.aria2.add_magnet(&magnet, download_path, proxy).await?,
            },
            TorrentEngine::Qbittorrent => match gid {
                Some(hash) => match self.qbittorrent.tell_status(&hash).await? {
                    Some(_) => {
                        self.qbittorrent.resume(&hash).await?;
                        hash
                    }
                    None => self.qbittorrent.add_magnet(&magnet, download_path).await?,
                },
                None => self.qbittorrent.add_magnet(&magnet, download_path).await?,
            },
        };
        {
            let mut tasks = self.tasks.lock().await;
            let task = tasks
                .get_mut(task_id)
                .ok_or_else(|| "Task not found".to_string())?;
            task.aria2_gid = Some(gid.clone());
            task.status = TaskStatus::Pending;
            task.error = None;
            task.speed.clear();
            task.eta.clear();
            persist_tasks_to_path(&self.history_path, &tasks)?;
        }
        self.spawn_torrent_monitor(app, task_id.to_string(), gid, torrent_engine)
            .await;
        Ok(())
    }

    pub async fn cancel_torrent_download(
        &self,
        app: &AppHandle,
        task_id: &str,
    ) -> Result<(), String> {
        let (torrent_engine, gid) = self.torrent_engine_and_gid(task_id).await?;
        match torrent_engine {
            TorrentEngine::Aria2 => self.aria2.remove(&gid).await?,
            TorrentEngine::Qbittorrent => self.qbittorrent.remove(&gid).await?,
        }
        self.set_torrent_status(app, task_id, TaskStatus::Cancelled, None)
            .await
    }

    pub async fn show_qbittorrent(&self) -> Result<(), String> {
        self.qbittorrent.show_window().await
    }

    async fn torrent_engine_and_gid(
        &self,
        task_id: &str,
    ) -> Result<(TorrentEngine, String), String> {
        let tasks = self.tasks.lock().await;
        let task = tasks
            .get(task_id)
            .ok_or_else(|| "Task not found".to_string())?;
        if task.task_type != TaskType::Torrent {
            return Err("Only BitTorrent tasks are supported by this operation".to_string());
        }
        let gid = task
            .aria2_gid
            .clone()
            .ok_or_else(|| "BitTorrent task has no active engine identifier".to_string())?;
        Ok((task.torrent_engine.clone(), gid))
    }

    async fn set_torrent_status(
        &self,
        app: &AppHandle,
        task_id: &str,
        status: TaskStatus,
        error: Option<String>,
    ) -> Result<(), String> {
        let (progress, downloaded_bytes, total_bytes) = {
            let mut tasks = self.tasks.lock().await;
            let snapshot = {
                let task = tasks
                    .get_mut(task_id)
                    .ok_or_else(|| "Task not found".to_string())?;
                task.status = status.clone();
                task.speed.clear();
                task.eta.clear();
                task.error = error;
                (task.progress, task.downloaded_bytes, task.total_bytes)
            };
            persist_tasks_to_path(&self.history_path, &tasks)?;
            snapshot
        };
        emit_progress_with_bytes(
            app,
            task_id,
            progress,
            "",
            "",
            downloaded_bytes,
            total_bytes,
            status,
            None,
        );
        Ok(())
    }

    async fn spawn_torrent_monitor(
        &self,
        app: &AppHandle,
        task_id: String,
        gid: String,
        torrent_engine: TorrentEngine,
    ) {
        match torrent_engine {
            TorrentEngine::Aria2 => tauri::async_runtime::spawn(run_torrent_monitor(
                app.clone(),
                self.tasks.clone(),
                self.history_path.clone(),
                self.aria2.clone(),
                task_id,
                gid,
            )),
            TorrentEngine::Qbittorrent => tauri::async_runtime::spawn(run_qbittorrent_monitor(
                app.clone(),
                self.tasks.clone(),
                self.history_path.clone(),
                self.qbittorrent.clone(),
                task_id,
                gid,
            )),
        };
    }

    pub async fn pause_file_download(&self, app: &AppHandle, task_id: &str) -> Result<(), String> {
        let (downloaded_bytes, total_bytes, progress) = {
            let mut tasks = self.tasks.lock().await;
            let details = {
                let task = tasks
                    .get_mut(task_id)
                    .ok_or_else(|| "Task not found".to_string())?;
                if !is_direct_transfer_task(task) {
                    return Err("Only direct file tasks can be paused".to_string());
                }
                if !matches!(task.status, TaskStatus::Pending | TaskStatus::Downloading) {
                    return Err("Task is not currently downloading".to_string());
                }
                task.status = TaskStatus::Paused;
                task.transfer_lanes = None;
                task.speed.clear();
                task.eta.clear();
                (task.downloaded_bytes, task.total_bytes, task.progress)
            };
            persist_tasks_to_path(&self.history_path, &tasks)?;
            if let Some(sender) = self.cancel_senders.lock().await.get(task_id) {
                let _ = sender.send(true);
            }
            details
        };

        self.limiter.notify();
        emit_progress_with_bytes(
            app,
            task_id,
            progress,
            "",
            "",
            downloaded_bytes,
            total_bytes,
            TaskStatus::Paused,
            None,
        );
        Ok(())
    }

    pub async fn resume_file_download(
        &self,
        app: &AppHandle,
        task_id: &str,
        proxy: &str,
        file_download_concurrency: u32,
    ) -> Result<(), String> {
        self.queue_existing_file_download(app, task_id, proxy, file_download_concurrency)
            .await
    }

    pub async fn retry_file_download(
        &self,
        app: &AppHandle,
        task_id: &str,
        proxy: &str,
        file_download_concurrency: u32,
    ) -> Result<(), String> {
        self.queue_existing_file_download(app, task_id, proxy, file_download_concurrency)
            .await
    }

    pub async fn cancel_file_download(&self, app: &AppHandle, task_id: &str) -> Result<(), String> {
        {
            let mut tasks = self.tasks.lock().await;
            let temp_filepath = {
                let task = tasks
                    .get_mut(task_id)
                    .ok_or_else(|| "Task not found".to_string())?;
                if !is_direct_transfer_task(task) {
                    return Err("Only direct file tasks can be cancelled here".to_string());
                }
                if task.status == TaskStatus::Completed {
                    return Err("Completed downloads cannot be cancelled".to_string());
                }
                task.status = TaskStatus::Cancelled;
                task.transfer_lanes = None;
                task.speed.clear();
                task.eta.clear();
                task.error = None;
                task.progress = 0.0;
                task.downloaded_bytes = 0;
                task.total_bytes = 0;
                task.direct_file_validator = None;
                task.temp_filepath.clone()
            };
            persist_tasks_to_path(&self.history_path, &tasks)?;
            if let Some(sender) = self.cancel_senders.lock().await.get(task_id) {
                let _ = sender.send(true);
            }
            if let Some(temp_filepath) = temp_filepath {
                let _ = tokio::fs::remove_file(temp_filepath).await;
            }
        }

        self.limiter.notify();
        emit_progress_with_bytes(
            app,
            task_id,
            0.0,
            "",
            "",
            0,
            0,
            TaskStatus::Cancelled,
            None,
        );
        Ok(())
    }

    async fn queue_existing_file_download(
        &self,
        app: &AppHandle,
        task_id: &str,
        proxy: &str,
        file_download_concurrency: u32,
    ) -> Result<(), String> {
        if self.active_file_tasks.lock().await.contains(task_id) {
            return Err("The previous download worker is still stopping".to_string());
        }

        let job = {
            let mut tasks = self.tasks.lock().await;
            let job = {
                let task = tasks
                    .get_mut(task_id)
                    .ok_or_else(|| "Task not found".to_string())?;
                if !is_direct_transfer_task(task) {
                    return Err("Only direct file tasks can be resumed".to_string());
                }
                if task.status == TaskStatus::Completed {
                    return Err("Completed direct file tasks must be started again".to_string());
                }
                if matches!(task.status, TaskStatus::Pending | TaskStatus::Downloading) {
                    return Err("Task is already downloading".to_string());
                }
                let filepath = task
                    .filepath
                    .as_deref()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from(&task.title));
                let temp_filepath = task
                    .temp_filepath
                    .as_deref()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| direct_part_path(&filepath));
                let existing_bytes = std::fs::metadata(&temp_filepath)
                    .map(|metadata| metadata.len())
                    .unwrap_or(0);
                task.status = TaskStatus::Pending;
                task.error = None;
                task.downloaded_bytes = existing_bytes;
                task.progress = if task.total_bytes > 0 {
                    (existing_bytes as f64 / task.total_bytes as f64 * 100.0).min(99.9)
                } else {
                    0.0
                };
                task.speed.clear();
                task.eta.clear();
                task.temp_filepath = Some(temp_filepath.to_string_lossy().to_string());
                DirectFileJob {
                    task_id: task.id.clone(),
                    url: task.url.clone(),
                    filepath,
                    temp_filepath,
                    proxy: proxy.to_string(),
                    validator: task.direct_file_validator.clone(),
                    max_connections: file_download_concurrency,
                }
            };
            persist_tasks_to_path(&self.history_path, &tasks)?;
            job
        };
        self.spawn_direct_file_download(app, job).await
    }

    async fn spawn_direct_file_download(
        &self,
        app: &AppHandle,
        job: DirectFileJob,
    ) -> Result<(), String> {
        {
            let mut active_file_tasks = self.active_file_tasks.lock().await;
            if !active_file_tasks.insert(job.task_id.clone()) {
                return Err("Task is already being downloaded".to_string());
            }
        }
        let (cancel_sender, cancel_receiver) = watch::channel(false);
        self.cancel_senders
            .lock()
            .await
            .insert(job.task_id.clone(), cancel_sender);
        tauri::async_runtime::spawn(run_direct_file_download(
            app.clone(),
            self.tasks.clone(),
            self.cancel_senders.clone(),
            self.active_file_tasks.clone(),
            self.limiter.clone(),
            self.history_path.clone(),
            job,
            cancel_receiver,
        ));
        Ok(())
    }

    pub async fn cancel_download(&self, app: &AppHandle, task_id: &str) -> Result<(), String> {
        let is_direct = {
            let tasks = self.tasks.lock().await;
            tasks.get(task_id).is_some_and(is_direct_transfer_task)
        };
        if is_direct {
            return self.cancel_file_download(app, task_id).await;
        }

        let sender = self.cancel_senders.lock().await.get(task_id).cloned();
        if let Some(sender) = sender {
            let _ = sender.send(true);
        }

        {
            let mut tasks = self.tasks.lock().await;
            let task = tasks
                .get_mut(task_id)
                .ok_or_else(|| "Task not found".to_string())?;

            if matches!(task.status, TaskStatus::Completed | TaskStatus::Failed) {
                return Err("Task is no longer active".to_string());
            }

            task.status = TaskStatus::Cancelled;
            task.fragments = None;
            task.speed.clear();
            task.eta.clear();
            persist_tasks_to_path(&self.history_path, &tasks)?;
        }

        if let Some(pid) = self.active_processes.lock().await.get(task_id).copied() {
            let _ = terminate_process_tree(pid).await;
        }

        self.limiter.notify();
        emit_progress(app, task_id, 0.0, "", "", TaskStatus::Cancelled, None);
        Ok(())
    }

    pub async fn completed_filepath(&self, task_id: &str) -> Result<PathBuf, String> {
        let task = {
            let tasks = self.tasks.lock().await;
            let task = tasks
                .get(task_id)
                .ok_or_else(|| "Task not found".to_string())?;

            if task.status != TaskStatus::Completed {
                return Err("Only completed downloads can be opened".to_string());
            }

            task.clone()
        };

        if task.task_type != TaskType::Video || is_direct_transfer_task(&task) {
            let filepath = task
                .filepath
                .as_deref()
                .map(PathBuf::from)
                .filter(|filepath| filepath.is_file())
                .ok_or_else(|| "Downloaded file is no longer available".to_string())?;
            return std::fs::canonicalize(filepath)
                .map_err(|error| format!("Downloaded file is no longer available: {error}"));
        }

        let filepath = match task.filepath.as_deref().map(PathBuf::from) {
            Some(filepath) if filepath.is_file() => filepath,
            _ => self.resolve_existing_filepath(&task).await?,
        };
        let canonical_filepath = std::fs::canonicalize(&filepath)
            .map_err(|error| format!("Downloaded file is no longer available: {}", error))?;

        let filepath_string = filepath.to_string_lossy().to_string();
        if task.filepath.as_deref() != Some(filepath_string.as_str()) {
            let mut tasks = self.tasks.lock().await;
            if let Some(task) = tasks.get_mut(task_id) {
                task.filepath = Some(filepath_string);
            }
            persist_tasks_to_path(&self.history_path, &tasks)?;
        }

        Ok(canonical_filepath)
    }

    async fn resolve_existing_filepath(&self, task: &DownloadTask) -> Result<PathBuf, String> {
        let config = crate::config::AppConfig::load();
        let target_dir = task.group_dir.as_deref().unwrap_or(&config.download_path);
        if let Some(filepath) = find_file_by_title(target_dir, &task.title) {
            return Ok(filepath);
        }

        let source =
            resolve_download_source(&self.runtime, &task.url, &task.format_id, &config.proxy)
                .await?;

        let filename_template = if task.group_id.is_some() {
            grouped_video_filename_template(
                &config.filename_template,
                task.group_index.or(task.playlist_index).unwrap_or(1),
                task.group_count.or(task.playlist_count).unwrap_or(1),
            )
        } else {
            config.filename_template.clone()
        };
        let output_template = PathBuf::from(target_dir)
            .join(&filename_template)
            .to_string_lossy()
            .to_string();
        let mut args = vec![
            "-f".to_string(),
            source.format_selector.clone(),
            "-o".to_string(),
            output_template,
            "--skip-download".to_string(),
            "--no-warnings".to_string(),
            "--print".to_string(),
            format!("{}%(filename)s", FILEPATH_MARKER),
            if task.is_playlist || task.playlist_index.is_some() {
                "--yes-playlist".to_string()
            } else {
                "--no-playlist".to_string()
            },
        ];
        append_output_encoding_args(&mut args);
        append_plugin_args(&mut args, self.runtime.ytdlp_plugin_dir.as_deref());
        append_download_item_args(&mut args, task.playlist_index);
        append_metadata_override_args(&mut args, &source);
        if !config.proxy.is_empty() {
            args.push("--proxy".to_string());
            args.push(config.proxy);
        }
        append_js_runtime_args(&mut args, self.runtime.deno_path.as_deref());
        if let Some(cookie_path) = crate::douyin_cookies::existing_cookie_file(&task.url) {
            args.push("--cookies".to_string());
            args.push(cookie_path.to_string_lossy().to_string());
        } else if let Some(cookie_path) = task
            .browser_cookie_file
            .as_deref()
            .map(PathBuf::from)
            .filter(|path| path.is_file())
        {
            args.push("--cookies".to_string());
            args.push(cookie_path.to_string_lossy().to_string());
        } else if let Some(browser) = task.browser.as_deref() {
            args.push("--cookies-from-browser".to_string());
            args.push(browser.to_string());
        }
        args.push("--".to_string());
        args.push(source.url);

        let output = hidden_command(&self.runtime.ytdlp_path)
            .args(&args)
            .output()
            .await
            .map_err(|error| format!("Failed to recover downloaded file path: {}", error))?;
        if !output.status.success() {
            return Err("Downloaded file path could not be recovered".to_string());
        }

        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(extract_reported_filepath)
            .map(PathBuf::from)
            .rfind(|path| path.is_file())
            .ok_or_else(|| {
                "Downloaded file could not be found in the download directory".to_string()
            })
    }

    pub async fn remove_task(&self, task_id: &str) -> Result<(), String> {
        let mut tasks = self.tasks.lock().await;
        let task = tasks
            .get(task_id)
            .ok_or_else(|| "Task not found".to_string())?;

        if matches!(
            task.status,
            TaskStatus::Pending | TaskStatus::Downloading | TaskStatus::Paused
        ) {
            return Err("Active downloads cannot be removed".to_string());
        }

        let removed = tasks
            .remove(task_id)
            .ok_or_else(|| "Task not found".to_string())?;
        if let Err(error) = persist_tasks_to_path(&self.history_path, &tasks) {
            tasks.insert(task_id.to_string(), removed);
            return Err(error);
        }
        Ok(())
    }

    pub async fn open_group_folder_target(
        &self,
        group_id: &str,
    ) -> Result<GroupFolderTarget, String> {
        let group_tasks = {
            let tasks = self.tasks.lock().await;
            tasks
                .values()
                .filter(|task| task.group_id.as_deref() == Some(group_id))
                .cloned()
                .collect::<Vec<_>>()
        };

        if group_tasks.is_empty() {
            return Err("Group not found".to_string());
        }

        for task in &group_tasks {
            if let Some(dir) = task.group_dir.as_deref().filter(|dir| !dir.is_empty()) {
                let path = PathBuf::from(dir);
                if path.is_dir() {
                    let canonical = std::fs::canonicalize(&path).unwrap_or(path);
                    return Ok(GroupFolderTarget::Directory(canonical));
                }
            }
        }

        let mut completed = group_tasks
            .into_iter()
            .filter(|task| task.status == TaskStatus::Completed)
            .collect::<Vec<_>>();
        completed.sort_by_key(|task| task.group_index.or(task.playlist_index).unwrap_or(u32::MAX));
        for task in completed {
            if let Some(filepath) = task
                .filepath
                .as_deref()
                .map(PathBuf::from)
                .filter(|path| path.is_file())
            {
                let canonical = std::fs::canonicalize(&filepath).unwrap_or(filepath);
                return Ok(GroupFolderTarget::File(canonical));
            }
        }

        Err("找不到该分组的下载文件夹".to_string())
    }

    pub async fn cancel_group(&self, app: &AppHandle, group_id: &str) -> Result<usize, String> {
        let active_ids = {
            let tasks = self.tasks.lock().await;
            tasks
                .values()
                .filter(|task| {
                    task.group_id.as_deref() == Some(group_id)
                        && matches!(task.status, TaskStatus::Pending | TaskStatus::Downloading)
                })
                .map(|task| task.id.clone())
                .collect::<Vec<_>>()
        };

        for task_id in &active_ids {
            let _ = self.cancel_download(app, task_id).await;
        }
        Ok(active_ids.len())
    }

    pub async fn remove_group(&self, group_id: &str) -> Result<usize, String> {
        let mut tasks = self.tasks.lock().await;
        let group_ids = tasks
            .iter()
            .filter(|(_, task)| task.group_id.as_deref() == Some(group_id))
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();

        if group_ids.is_empty() {
            return Err("Group not found".to_string());
        }

        let has_active = group_ids.iter().any(|id| {
            tasks.get(id).is_some_and(|task| {
                matches!(
                    task.status,
                    TaskStatus::Pending | TaskStatus::Downloading | TaskStatus::Paused
                )
            })
        });
        if has_active {
            return Err("Active downloads cannot be removed".to_string());
        }

        let removed = group_ids
            .into_iter()
            .filter_map(|id| tasks.remove(&id).map(|task| (id, task)))
            .collect::<Vec<_>>();
        let count = removed.len();

        if let Err(error) = persist_tasks_to_path(&self.history_path, &tasks) {
            for (id, task) in removed {
                tasks.insert(id, task);
            }
            return Err(error);
        }
        Ok(count)
    }

    pub async fn retry_group_failed(
        &self,
        app: &AppHandle,
        group_id: &str,
        config: &AppConfig,
    ) -> Result<Vec<String>, String> {
        let mut failed_tasks = {
            let tasks = self.tasks.lock().await;
            tasks
                .values()
                .filter(|task| {
                    task.group_id.as_deref() == Some(group_id)
                        && matches!(task.status, TaskStatus::Failed | TaskStatus::Cancelled)
                })
                .cloned()
                .collect::<Vec<_>>()
        };
        failed_tasks
            .sort_by_key(|task| task.group_index.or(task.playlist_index).unwrap_or(u32::MAX));

        let mut new_ids = Vec::with_capacity(failed_tasks.len());
        for original in failed_tasks {
            let old_id = original.id.clone();
            let new_id = self.retry_media_task(app, original, config).await?;
            let _ = self.remove_task(&old_id).await;
            new_ids.push(new_id);
        }
        Ok(new_ids)
    }

    pub async fn clear_history(&self) -> Result<usize, String> {
        self.clear_terminal_records(true).await.map(|ids| ids.len())
    }

    pub async fn clear_invalid_records(&self) -> Result<Vec<String>, String> {
        self.clear_terminal_records(false).await
    }

    async fn clear_terminal_records(&self, include_completed: bool) -> Result<Vec<String>, String> {
        let download_path = crate::config::AppConfig::load().download_path;
        let mut tasks = self.tasks.lock().await;
        let terminal_ids = tasks
            .iter()
            .filter(|(_, task)| {
                matches!(task.status, TaskStatus::Failed | TaskStatus::Cancelled)
                    || (include_completed && task.status == TaskStatus::Completed)
                    || (!include_completed && completed_file_missing(task, &download_path))
            })
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();

        if terminal_ids.is_empty() {
            return Ok(Vec::new());
        }

        let removed = terminal_ids
            .into_iter()
            .filter_map(|id| tasks.remove(&id).map(|task| (id, task)))
            .collect::<Vec<_>>();

        if let Err(error) = persist_tasks_to_path(&self.history_path, &tasks) {
            for (id, task) in removed {
                tasks.insert(id, task);
            }
            return Err(error);
        }

        Ok(removed.into_iter().map(|(id, _)| id).collect())
    }
}

#[derive(Serialize)]
pub struct TaskRecord {
    #[serde(flatten)]
    pub(crate) task: DownloadTask,
    pub(crate) file_missing: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    transfer_lanes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fragments: Option<FragmentProgress>,
}

impl TaskRecord {
    pub(crate) fn new(task: DownloadTask, download_path: &str) -> Self {
        let file_missing = completed_file_missing(&task, download_path);
        let transfer_lanes = task.transfer_lanes;
        let fragments = task.fragments;
        Self {
            task,
            file_missing,
            transfer_lanes,
            fragments,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum DownloadedFileState {
    Available,
    Missing,
    Unreadable,
}

#[derive(Serialize)]
pub struct DownloadDetails {
    filepath: Option<String>,
    extension: Option<String>,
    size_bytes: Option<u64>,
    is_directory: bool,
    file_state: DownloadedFileState,
    completed_at: Option<u64>,
    modified_at: Option<u64>,
}

impl DownloadDetails {
    pub(crate) fn new(task: DownloadTask, download_path: &str) -> Self {
        let mut filepath = task
            .filepath
            .filter(|path| !path.is_empty())
            .map(PathBuf::from);
        let mut metadata = filepath.as_deref().map(std::fs::metadata);
        let path_missing = |result: Option<&std::io::Result<std::fs::Metadata>>| {
            result.is_none_or(|result| {
                result.as_ref().is_err_and(|error| {
                    matches!(
                        error.kind(),
                        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                    )
                })
            })
        };
        let search_dir = task.group_dir.as_deref().unwrap_or(download_path);
        if task.task_type == TaskType::Video && path_missing(metadata.as_ref()) {
            if let Some(path) = find_file_by_title(search_dir, &task.title) {
                metadata = Some(std::fs::metadata(&path));
                filepath = Some(path);
            }
        }

        let file_state = if path_missing(metadata.as_ref()) {
            DownloadedFileState::Missing
        } else if metadata.as_ref().is_some_and(Result::is_ok) {
            DownloadedFileState::Available
        } else {
            DownloadedFileState::Unreadable
        };
        let metadata = metadata.and_then(Result::ok);
        let is_directory = metadata.as_ref().is_some_and(std::fs::Metadata::is_dir);
        let extension = filepath
            .as_deref()
            .filter(|_| !is_directory)
            .and_then(Path::extension)
            .and_then(OsStr::to_str)
            .filter(|ext| !ext.is_empty())
            .map(str::to_owned);
        let size_bytes = if task.task_type == TaskType::Torrent && task.total_bytes > 0 {
            Some(task.total_bytes)
        } else {
            metadata
                .as_ref()
                .filter(|file| file.is_file())
                .map(std::fs::Metadata::len)
        };
        let modified_at = metadata
            .filter(|file| file.is_file())
            .and_then(|file| file.modified().ok())
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .and_then(|duration| duration.as_millis().try_into().ok());

        Self {
            filepath: filepath.map(|path| path.to_string_lossy().into_owned()),
            extension,
            size_bytes,
            is_directory,
            file_state,
            completed_at: task.completed_at,
            modified_at,
        }
    }
}

fn completed_file_missing(task: &DownloadTask, download_path: &str) -> bool {
    if task.status != TaskStatus::Completed {
        return false;
    }
    if let Some(path) = task.filepath.as_deref().filter(|path| !path.is_empty()) {
        match std::fs::metadata(path) {
            Ok(_) => return false,
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) => {}
            // Inaccessible storage does not prove that the file was deleted.
            Err(_) => return false,
        }
    }
    if task.task_type == TaskType::Video {
        let search_dir = task.group_dir.as_deref().unwrap_or(download_path);
        // Match the existing Open Download recovery before declaring an old
        // record invalid. Do not perform network extraction during cleanup.
        match std::fs::read_dir(search_dir) {
            Ok(_) => {
                if find_file_by_title(search_dir, &task.title).is_some() {
                    return false;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return false,
        }
    }
    true
}

async fn run_torrent_monitor(
    app: AppHandle,
    tasks: Arc<Mutex<HashMap<String, DownloadTask>>>,
    history_path: PathBuf,
    aria2: Aria2Client,
    task_id: String,
    mut gid: String,
) {
    loop {
        let aria_status = match aria2.tell_status(&gid).await {
            Ok(status) => status,
            Err(error) => {
                let should_fail = {
                    let tasks = tasks.lock().await;
                    tasks.get(&task_id).is_some_and(|task| {
                        task.task_type == TaskType::Torrent
                            && task.aria2_gid.as_deref() == Some(gid.as_str())
                            && !matches!(task.status, TaskStatus::Paused | TaskStatus::Cancelled)
                    })
                };
                if should_fail {
                    let snapshot =
                        set_torrent_monitor_error(&tasks, &history_path, &task_id, error).await;
                    if let Some((progress, downloaded_bytes, total_bytes)) = snapshot {
                        emit_progress_with_bytes(
                            &app,
                            &task_id,
                            progress,
                            "",
                            "",
                            downloaded_bytes,
                            total_bytes,
                            TaskStatus::Failed,
                            None,
                        );
                    }
                }
                return;
            }
        };

        let Some(snapshot) =
            apply_torrent_status(&tasks, &history_path, &task_id, &gid, aria_status).await
        else {
            return;
        };
        let _ = app.emit("download-task-added", snapshot.task.clone());
        emit_progress_with_bytes(
            &app,
            &task_id,
            snapshot.progress,
            &snapshot.speed,
            &snapshot.eta,
            snapshot.downloaded_bytes,
            snapshot.total_bytes,
            snapshot.status.clone(),
            snapshot.filepath.clone(),
        );
        if let Some(next_gid) = snapshot.next_gid {
            gid = next_gid;
            continue;
        }
        if matches!(
            snapshot.status,
            TaskStatus::Paused | TaskStatus::Completed | TaskStatus::Failed | TaskStatus::Cancelled
        ) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(750)).await;
    }
}

async fn run_qbittorrent_monitor(
    app: AppHandle,
    tasks: Arc<Mutex<HashMap<String, DownloadTask>>>,
    history_path: PathBuf,
    qbittorrent: QbittorrentClient,
    task_id: String,
    hash: String,
) {
    let mut missing_statuses = 0u8;
    loop {
        let qbittorrent_status = match qbittorrent.tell_status(&hash).await {
            Ok(Some(status)) => {
                missing_statuses = 0;
                status
            }
            Ok(None) => {
                missing_statuses = missing_statuses.saturating_add(1);
                if missing_statuses < 20 {
                    tokio::time::sleep(Duration::from_millis(750)).await;
                    continue;
                }
                let error = "qBittorrent did not retain the BitTorrent task".to_string();
                let snapshot =
                    set_torrent_monitor_error(&tasks, &history_path, &task_id, error).await;
                if let Some((progress, downloaded_bytes, total_bytes)) = snapshot {
                    emit_progress_with_bytes(
                        &app,
                        &task_id,
                        progress,
                        "",
                        "",
                        downloaded_bytes,
                        total_bytes,
                        TaskStatus::Failed,
                        None,
                    );
                }
                return;
            }
            Err(error) => {
                let should_fail = {
                    let tasks = tasks.lock().await;
                    tasks.get(&task_id).is_some_and(|task| {
                        task.task_type == TaskType::Torrent
                            && task.torrent_engine == TorrentEngine::Qbittorrent
                            && task.aria2_gid.as_deref() == Some(hash.as_str())
                            && !matches!(task.status, TaskStatus::Paused | TaskStatus::Cancelled)
                    })
                };
                if should_fail {
                    let snapshot =
                        set_torrent_monitor_error(&tasks, &history_path, &task_id, error).await;
                    if let Some((progress, downloaded_bytes, total_bytes)) = snapshot {
                        emit_progress_with_bytes(
                            &app,
                            &task_id,
                            progress,
                            "",
                            "",
                            downloaded_bytes,
                            total_bytes,
                            TaskStatus::Failed,
                            None,
                        );
                    }
                }
                return;
            }
        };

        let Some(snapshot) =
            apply_qbittorrent_status(&tasks, &history_path, &task_id, &hash, qbittorrent_status)
                .await
        else {
            return;
        };
        let _ = app.emit("download-task-added", snapshot.task.clone());
        emit_progress_with_bytes(
            &app,
            &task_id,
            snapshot.progress,
            &snapshot.speed,
            &snapshot.eta,
            snapshot.downloaded_bytes,
            snapshot.total_bytes,
            snapshot.status.clone(),
            snapshot.filepath.clone(),
        );
        if matches!(
            snapshot.status,
            TaskStatus::Paused | TaskStatus::Completed | TaskStatus::Failed | TaskStatus::Cancelled
        ) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(750)).await;
    }
}

struct TorrentTaskSnapshot {
    task: DownloadTask,
    status: TaskStatus,
    progress: f64,
    speed: String,
    eta: String,
    downloaded_bytes: u64,
    total_bytes: u64,
    filepath: Option<String>,
    next_gid: Option<String>,
}

async fn apply_torrent_status(
    tasks: &Arc<Mutex<HashMap<String, DownloadTask>>>,
    history_path: &Path,
    task_id: &str,
    gid: &str,
    aria_status: Aria2TaskStatus,
) -> Option<TorrentTaskSnapshot> {
    let next_gid = (aria_status.status == "complete")
        .then(|| aria_status.followed_by.first().cloned())
        .flatten();
    let status = if next_gid.is_some() {
        TaskStatus::Pending
    } else {
        match aria_status.status.as_str() {
            "active" => TaskStatus::Downloading,
            "waiting" => TaskStatus::Pending,
            "paused" => TaskStatus::Paused,
            "complete" => TaskStatus::Completed,
            "removed" => TaskStatus::Cancelled,
            _ => TaskStatus::Failed,
        }
    };
    let mut tasks = tasks.lock().await;
    let task = tasks.get_mut(task_id)?;
    if task.task_type != TaskType::Torrent
        || task.torrent_engine != TorrentEngine::Aria2
        || task.aria2_gid.as_deref() != Some(gid)
    {
        return None;
    }
    if let Some(name) = aria_status
        .bittorrent
        .as_ref()
        .and_then(|torrent| torrent.info.as_ref())
        .map(|info| info.name.trim())
        .filter(|name| !name.is_empty())
    {
        task.title = name.to_string();
    }
    if let Some(next_gid) = next_gid.as_ref() {
        task.aria2_gid = Some(next_gid.clone());
        task.status = TaskStatus::Pending;
        task.progress = 0.0;
        task.speed.clear();
        task.eta.clear();
        task.error = None;
        task.filepath = None;
        task.downloaded_bytes = 0;
        task.total_bytes = 0;
    } else {
        task.status = status.clone();
        task.downloaded_bytes = aria_status.completed_length;
        task.total_bytes = aria_status.total_length;
        task.progress = percentage(aria_status.completed_length, aria_status.total_length);
        task.speed = if status == TaskStatus::Downloading {
            format_transfer_rate(aria_status.download_speed as f64)
        } else {
            String::new()
        };
        task.eta = if status == TaskStatus::Downloading
            && aria_status.total_length > aria_status.completed_length
            && aria_status.download_speed > 0
        {
            format_remaining_time(
                (aria_status.total_length - aria_status.completed_length) as f64
                    / aria_status.download_speed as f64,
            )
        } else {
            String::new()
        };
    }
    if next_gid.is_some() {
        task.error = None;
    } else if status == TaskStatus::Failed {
        task.error = Some(if aria_status.error_message.trim().is_empty() {
            "BitTorrent download failed".to_string()
        } else {
            aria_status.error_message
        });
    } else if status == TaskStatus::Completed {
        task.completed_at
            .get_or_insert_with(unix_timestamp_millis);
        task.error = None;
        task.progress = 100.0;
        task.filepath = aria_status.files.first().map(|file| file.path.clone());
    }
    let snapshot = TorrentTaskSnapshot {
        task: task.clone(),
        status,
        progress: task.progress,
        speed: task.speed.clone(),
        eta: task.eta.clone(),
        downloaded_bytes: task.downloaded_bytes,
        total_bytes: task.total_bytes,
        filepath: (task.status == TaskStatus::Completed)
            .then(|| task.filepath.clone())
            .flatten(),
        next_gid,
    };
    let _ = persist_tasks_to_path(history_path, &tasks);
    Some(snapshot)
}

async fn apply_qbittorrent_status(
    tasks: &Arc<Mutex<HashMap<String, DownloadTask>>>,
    history_path: &Path,
    task_id: &str,
    hash: &str,
    qbittorrent_status: QbittorrentTaskStatus,
) -> Option<TorrentTaskSnapshot> {
    let status = qbittorrent_task_status(&qbittorrent_status);
    let mut tasks = tasks.lock().await;
    let task = tasks.get_mut(task_id)?;
    if task.task_type != TaskType::Torrent
        || task.torrent_engine != TorrentEngine::Qbittorrent
        || task.aria2_gid.as_deref() != Some(hash)
    {
        return None;
    }
    if !qbittorrent_status.name.trim().is_empty() {
        task.title = qbittorrent_status.name.trim().to_string();
    }
    task.status = status.clone();
    task.downloaded_bytes = qbittorrent_status.downloaded;
    task.total_bytes = u64::try_from(qbittorrent_status.total_size.max(qbittorrent_status.size))
        .unwrap_or_default();
    task.progress = if task.total_bytes > 0 {
        (qbittorrent_status.progress * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    task.speed = if status == TaskStatus::Downloading {
        format_transfer_rate(qbittorrent_status.dlspeed as f64)
    } else {
        String::new()
    };
    task.eta = if status == TaskStatus::Downloading
        && task.total_bytes > task.downloaded_bytes
        && qbittorrent_status.dlspeed > 0
    {
        format_remaining_time(
            (task.total_bytes - task.downloaded_bytes) as f64 / qbittorrent_status.dlspeed as f64,
        )
    } else {
        String::new()
    };
    if status == TaskStatus::Failed {
        task.error = Some(format!(
            "qBittorrent reported torrent state: {}",
            qbittorrent_status.state
        ));
    } else {
        task.error = None;
    }
    if status == TaskStatus::Completed {
        task.completed_at
            .get_or_insert_with(unix_timestamp_millis);
        task.progress = 100.0;
        if let Some(content_path) = qbittorrent_status
            .content_path
            .as_deref()
            .filter(|path| !path.trim().is_empty())
        {
            task.filepath = Some(content_path.to_string());
        }
    }
    let snapshot = TorrentTaskSnapshot {
        task: task.clone(),
        status,
        progress: task.progress,
        speed: task.speed.clone(),
        eta: task.eta.clone(),
        downloaded_bytes: task.downloaded_bytes,
        total_bytes: task.total_bytes,
        filepath: (task.status == TaskStatus::Completed)
            .then(|| task.filepath.clone())
            .flatten(),
        next_gid: None,
    };
    let _ = persist_tasks_to_path(history_path, &tasks);
    Some(snapshot)
}

fn qbittorrent_task_status(status: &QbittorrentTaskStatus) -> TaskStatus {
    match status.state.as_str() {
        "metaDL" | "forcedMetaDL" | "queuedDL" => TaskStatus::Pending,
        "pausedDL" => TaskStatus::Paused,
        "stoppedDL" if status.progress >= 1.0 => TaskStatus::Completed,
        "stoppedDL" => TaskStatus::Paused,
        "uploading" | "stalledUP" | "queuedUP" | "forcedUP" | "pausedUP" | "stoppedUP" => {
            TaskStatus::Completed
        }
        "error" | "missingFiles" => TaskStatus::Failed,
        _ => TaskStatus::Downloading,
    }
}

async fn set_torrent_monitor_error(
    tasks: &Arc<Mutex<HashMap<String, DownloadTask>>>,
    history_path: &Path,
    task_id: &str,
    error: String,
) -> Option<(f64, u64, u64)> {
    let mut tasks = tasks.lock().await;
    let task = tasks.get_mut(task_id)?;
    if task.task_type != TaskType::Torrent {
        return None;
    }
    task.status = TaskStatus::Failed;
    task.speed.clear();
    task.eta.clear();
    task.error = Some(error);
    let snapshot = (task.progress, task.downloaded_bytes, task.total_bytes);
    let _ = persist_tasks_to_path(history_path, &tasks);
    Some(snapshot)
}

#[allow(clippy::too_many_arguments)]
async fn run_direct_file_download(
    app: AppHandle,
    tasks: Arc<Mutex<HashMap<String, DownloadTask>>>,
    cancel_senders: Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
    active_file_tasks: Arc<Mutex<HashSet<String>>>,
    limiter: Arc<DownloadLimiter>,
    history_path: PathBuf,
    job: DirectFileJob,
    mut cancelled: watch::Receiver<bool>,
) {
    if !limiter.acquire(&mut cancelled).await {
        finalize_direct_file_task(
            &app,
            &tasks,
            &history_path,
            &job,
            DirectFileOutcome::Interrupted,
        )
        .await;
        cleanup_direct_file_runtime(&cancel_senders, &active_file_tasks, &job.task_id).await;
        return;
    }

    let outcome = if *cancelled.borrow() || !set_downloading(&tasks, &job.task_id).await {
        DirectFileOutcome::Interrupted
    } else {
        download_direct_file(&app, &tasks, &history_path, &job, &mut cancelled).await
    };

    limiter.release().await;
    finalize_direct_file_task(&app, &tasks, &history_path, &job, outcome).await;
    cleanup_direct_file_runtime(&cancel_senders, &active_file_tasks, &job.task_id).await;
}

async fn download_direct_file(
    app: &AppHandle,
    tasks: &Arc<Mutex<HashMap<String, DownloadTask>>>,
    history_path: &Path,
    job: &DirectFileJob,
    cancelled: &mut watch::Receiver<bool>,
) -> DirectFileOutcome {
    let result = direct_file::download(
        &job.url,
        &job.proxy,
        &job.temp_filepath,
        job.validator.clone(),
        u64::from(job.max_connections),
        cancelled,
        |progress: direct_file::Progress| async move {
            let bytes_per_second = progress.bytes_per_second;
            let speed = format_transfer_rate(bytes_per_second);
            let eta = if progress.total > progress.downloaded && bytes_per_second > 1.0 {
                format_remaining_time(
                    (progress.total - progress.downloaded) as f64 / bytes_per_second,
                )
            } else {
                String::new()
            };
            let event = DownloadProgress {
                task_id: job.task_id.clone(),
                percent: percentage(progress.downloaded, progress.total),
                speed,
                eta,
                downloaded_bytes: progress.downloaded,
                total_bytes: progress.total,
                status: TaskStatus::Downloading,
                filepath: None,
                transfer_lanes: progress.transfer_lanes,
                fragments: None,
            };
            report_direct_file_progress(app, tasks, history_path, event, progress.validator).await
        },
    )
    .await;

    match result {
        Ok(()) => DirectFileOutcome::Completed,
        Err(TransferError::Interrupted) => DirectFileOutcome::Interrupted,
        Err(TransferError::Failed(error)) => DirectFileOutcome::Failed(error),
    }
}

async fn report_direct_file_progress(
    app: &AppHandle,
    tasks: &Arc<Mutex<HashMap<String, DownloadTask>>>,
    history_path: &Path,
    event: DownloadProgress,
    validator: Option<String>,
) -> Result<(), String> {
    let mut tasks = tasks.lock().await;
    let Some(task) = tasks.get_mut(&event.task_id) else {
        return Ok(());
    };
    if !is_direct_transfer_task(task) || task.status != TaskStatus::Downloading {
        return Ok(());
    }
    task.downloaded_bytes = event.downloaded_bytes;
    task.total_bytes = event.total_bytes;
    task.transfer_lanes = event.transfer_lanes;
    task.progress = event.percent;
    task.speed.clone_from(&event.speed);
    task.eta.clone_from(&event.eta);
    let previous_validator =
        std::mem::replace(&mut task.direct_file_validator, validator.clone());
    if let Err(error) = persist_tasks_to_path(history_path, &tasks) {
        if previous_validator != validator {
            if let Some(task) = tasks.get_mut(&event.task_id) {
                task.direct_file_validator = previous_validator;
            }
            return Err(error);
        }
    }
    let _ = app.emit("download-progress", event);
    Ok(())
}

async fn finalize_direct_file_task(
    app: &AppHandle,
    tasks: &Arc<Mutex<HashMap<String, DownloadTask>>>,
    history_path: &Path,
    job: &DirectFileJob,
    outcome: DirectFileOutcome,
) {
    let (status, progress, speed, eta, downloaded_bytes, total_bytes, filepath) = {
        let mut tasks = tasks.lock().await;
        let details = {
            let Some(task) = tasks.get_mut(&job.task_id) else {
                return;
            };
            if !is_direct_transfer_task(task) {
                return;
            }
            task.transfer_lanes = None;
            if task.status == TaskStatus::Cancelled {
                let _ = tokio::fs::remove_file(&job.temp_filepath).await;
            }
            if task.status == TaskStatus::Downloading {
                let outcome = match outcome {
                    DirectFileOutcome::Completed => {
                        match tokio::fs::rename(&job.temp_filepath, &job.filepath).await {
                            Ok(()) => DirectFileOutcome::Completed,
                            Err(error) => DirectFileOutcome::Failed(format!(
                                "Failed to finish download: {error}"
                            )),
                        }
                    }
                    outcome => outcome,
                };
                match outcome {
                    DirectFileOutcome::Completed => {
                        task.status = TaskStatus::Completed;
                        task.completed_at = Some(unix_timestamp_millis());
                        task.progress = 100.0;
                        task.downloaded_bytes = task.total_bytes.max(task.downloaded_bytes);
                        task.speed.clear();
                        task.eta.clear();
                        task.error = None;
                        task.temp_filepath = None;
                        task.direct_file_validator = None;
                    }
                    DirectFileOutcome::Interrupted => {
                        task.status = TaskStatus::Paused;
                        task.speed.clear();
                        task.eta.clear();
                    }
                    DirectFileOutcome::Failed(error) => {
                        task.status = TaskStatus::Failed;
                        task.speed.clear();
                        task.eta.clear();
                        task.error = Some(error);
                    }
                }
            }
            (
                task.status.clone(),
                task.progress,
                task.speed.clone(),
                task.eta.clone(),
                task.downloaded_bytes,
                task.total_bytes,
                (task.status == TaskStatus::Completed)
                    .then(|| job.filepath.to_string_lossy().to_string()),
            )
        };
        let _ = persist_tasks_to_path(history_path, &tasks);
        details
    };
    emit_progress_with_bytes(
        app,
        &job.task_id,
        progress,
        &speed,
        &eta,
        downloaded_bytes,
        total_bytes,
        status,
        filepath,
    );
}

async fn cleanup_direct_file_runtime(
    cancel_senders: &Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
    active_file_tasks: &Arc<Mutex<HashSet<String>>>,
    task_id: &str,
) {
    cancel_senders.lock().await.remove(task_id);
    active_file_tasks.lock().await.remove(task_id);
}

fn validate_direct_file_url(url: &str) -> Result<(), String> {
    validate_media_url(url)
}

fn validate_magnet_url(value: &str) -> Result<(), String> {
    let url = url::Url::parse(value).map_err(|_| "Invalid magnet link".to_string())?;
    if url.scheme() != "magnet" {
        return Err("Only magnet links are supported for BitTorrent downloads".to_string());
    }
    let has_info_hash = url.query_pairs().any(|(name, value)| {
        let value = value.trim();
        name.eq_ignore_ascii_case("xt")
            && value
                .get(..9)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("urn:btih:"))
            && value
                .get(9..)
                .is_some_and(|info_hash| !info_hash.trim().is_empty())
    });
    has_info_hash
        .then_some(())
        .ok_or_else(|| "Magnet link does not contain a BitTorrent info hash".to_string())
}

fn filename_from_url(url: &str) -> String {
    let filename = url::Url::parse(url)
        .ok()
        .and_then(|parsed| {
            parsed
                .path_segments()
                .and_then(|mut segments| segments.next_back())
                .filter(|segment| !segment.is_empty())
                .map(str::to_string)
        })
        .map(|filename| sanitize_filename(&filename))
        .filter(|filename| !filename.is_empty());
    filename.unwrap_or_else(|| "download".to_string())
}

fn sanitize_filename(filename: &str) -> String {
    let sanitized = filename
        .trim()
        .chars()
        .map(|character| match character {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            character if character.is_control() => '_',
            character => character,
        })
        .collect::<String>();
    let sanitized = sanitized.trim_matches(|character| character == '.' || character == ' ');
    if sanitized.is_empty() || matches!(sanitized, "." | "..") {
        return String::new();
    }
    sanitized.chars().take(180).collect()
}

fn allocate_direct_file_paths(
    download_path: &str,
    filename: &str,
    tasks: &HashMap<String, DownloadTask>,
) -> Result<(PathBuf, PathBuf), String> {
    let directory = PathBuf::from(download_path);
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("Failed to create download directory: {error}"))?;
    for suffix in 0..10_000_u32 {
        let candidate_name = if suffix == 0 {
            filename.to_string()
        } else {
            suffixed_filename(filename, suffix)
        };
        let filepath = directory.join(candidate_name);
        let temp_filepath = direct_part_path(&filepath);
        let reserved = tasks.values().any(|task| {
            is_direct_transfer_task(task)
                && task.status != TaskStatus::Completed
                && [task.filepath.as_deref(), task.temp_filepath.as_deref()]
                    .into_iter()
                    .flatten()
                    .map(Path::new)
                    .any(|path| path == filepath || path == temp_filepath)
        });
        if !reserved && !filepath.exists() && !temp_filepath.exists() {
            return Ok((filepath, temp_filepath));
        }
    }
    Err("Could not find an available filename in the download directory".to_string())
}

fn direct_part_path(filepath: &Path) -> PathBuf {
    let filename = filepath
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("download");
    filepath.with_file_name(format!("{filename}.superdownloader.part"))
}

fn suffixed_filename(filename: &str, suffix: u32) -> String {
    let path = Path::new(filename);
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or(filename);
    match path.extension().and_then(|value| value.to_str()) {
        Some(extension) if !extension.is_empty() => format!("{stem} ({suffix}).{extension}"),
        _ => format!("{stem} ({suffix})"),
    }
}

fn percentage(downloaded_bytes: u64, total_bytes: u64) -> f64 {
    if total_bytes == 0 {
        0.0
    } else {
        (downloaded_bytes as f64 / total_bytes as f64 * 100.0).clamp(0.0, 100.0)
    }
}

fn format_transfer_rate(bytes_per_second: f64) -> String {
    if !bytes_per_second.is_finite() || bytes_per_second <= 0.0 {
        return String::new();
    }
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes_per_second;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}/s", UNITS[unit])
}

fn format_remaining_time(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return String::new();
    }
    let seconds = seconds.ceil() as u64;
    if seconds >= 3600 {
        format!("{}h {:02}m", seconds / 3600, (seconds % 3600) / 60)
    } else if seconds >= 60 {
        format!("{}m {:02}s", seconds / 60, seconds % 60)
    } else {
        format!("{seconds}s")
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_download(
    app: AppHandle,
    tasks: Arc<Mutex<HashMap<String, DownloadTask>>>,
    active_processes: Arc<Mutex<HashMap<String, u32>>>,
    cancel_senders: Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
    limiter: Arc<DownloadLimiter>,
    ytdlp_gate: Arc<RwLock<()>>,
    runtime: DownloadRuntime,
    history_path: PathBuf,
    job: DownloadJob,
    mut cancelled: watch::Receiver<bool>,
) {
    if !limiter.acquire(&mut cancelled).await {
        set_cancelled(&tasks, &history_path, &job.task_id).await;
        emit_progress(&app, &job.task_id, 0.0, "", "", TaskStatus::Cancelled, None);
        cleanup_task_runtime(&active_processes, &cancel_senders, &job.task_id).await;
        return;
    }

    let _gate = ytdlp_gate.read().await;

    if *cancelled.borrow() || !set_downloading(&tasks, &job.task_id).await {
        limiter.release().await;
        cleanup_task_runtime(&active_processes, &cancel_senders, &job.task_id).await;
        return;
    }

    emit_progress(
        &app,
        &job.task_id,
        0.0,
        "",
        "",
        TaskStatus::Downloading,
        None,
    );

    let mut outcome = execute_download(
        &app,
        &tasks,
        &active_processes,
        &runtime,
        &job,
        &mut cancelled,
    )
    .await;

    let mut attempt = 1;
    while attempt < ZHIHU_DOWNLOAD_MAX_ATTEMPTS
        && !outcome.cancelled
        && !*cancelled.borrow()
        && outcome
            .error
            .as_deref()
            .is_some_and(|error| is_retryable_zhihu_download_error(&job.url, error))
    {
        tokio::time::sleep(std::time::Duration::from_secs(attempt as u64)).await;
        if *cancelled.borrow() {
            break;
        }

        attempt += 1;
        outcome = execute_download(
            &app,
            &tasks,
            &active_processes,
            &runtime,
            &job,
            &mut cancelled,
        )
        .await;
    }

    limiter.release().await;

    let already_cancelled = {
        let tasks = tasks.lock().await;
        tasks
            .get(&job.task_id)
            .is_some_and(|task| task.status == TaskStatus::Cancelled)
    };
    let was_cancelled = outcome.cancelled || *cancelled.borrow() || already_cancelled;
    let final_status = resolve_final_status(outcome.success, was_cancelled);

    let final_filepath = {
        let mut tasks = tasks.lock().await;
        let filepath = if let Some(task) = tasks.get_mut(&job.task_id) {
            task.status = final_status.clone();
            task.fragments = None;
            task.speed.clear();
            task.eta.clear();
            if final_status == TaskStatus::Completed {
                task.completed_at = Some(unix_timestamp_millis());
                task.progress = 100.0;
                task.error = None;
            } else if final_status == TaskStatus::Failed {
                task.error = Some(
                    outcome
                        .error
                        .unwrap_or_else(|| "yt-dlp exited with an error".to_string()),
                );
            }
            task.filepath.clone()
        } else {
            None
        };
        let _ = persist_tasks_to_path(&history_path, &tasks);
        filepath
    };

    emit_progress(
        &app,
        &job.task_id,
        if final_status == TaskStatus::Completed {
            100.0
        } else {
            0.0
        },
        "",
        "",
        final_status,
        final_filepath,
    );

    cleanup_task_runtime(&active_processes, &cancel_senders, &job.task_id).await;
}

fn is_retryable_zhihu_download_error(url: &str, error: &str) -> bool {
    if !crate::zhihu::is_answer_url(url) {
        return false;
    }

    let error = error.to_ascii_lowercase();
    [
        "eof occurred in violation of protocol",
        "unexpected_eof_while_reading",
        "ssleoferror",
        "connection reset by peer",
        "connection aborted",
        "remote end closed connection",
        "operation timed out",
        "http error 403",
        "http error 429",
        "http error 500",
        "http error 502",
        "http error 503",
        "http error 504",
    ]
    .iter()
    .any(|pattern| error.contains(pattern))
}

async fn execute_download(
    app: &AppHandle,
    tasks: &Arc<Mutex<HashMap<String, DownloadTask>>>,
    active_processes: &Arc<Mutex<HashMap<String, u32>>>,
    runtime: &DownloadRuntime,
    job: &DownloadJob,
    cancelled: &mut watch::Receiver<bool>,
) -> DownloadOutcome {
    let output_template = PathBuf::from(&job.download_path)
        .join(&job.filename_template)
        .to_string_lossy()
        .to_string();

    let douyin_cookie_path = if crate::douyin_cookies::is_douyin_url(&job.url) {
        match crate::douyin_cookies::ensure_cookie_file(
            &job.url,
            &job.proxy,
            runtime.deno_path.as_deref(),
            &runtime.douyin_cookie_gate,
            false,
        )
        .await
        {
            Ok(path) => Some(path),
            Err(error) => {
                return DownloadOutcome {
                    success: false,
                    cancelled: *cancelled.borrow(),
                    error: Some(error),
                };
            }
        }
    } else {
        None
    };

    let source = match resolve_download_source(runtime, &job.url, &job.format_id, &job.proxy).await
    {
        Ok(source) => source,
        Err(error) => {
            return DownloadOutcome {
                success: false,
                cancelled: *cancelled.borrow(),
                error: Some(error),
            };
        }
    };
    let mut args = vec![
        "-f".to_string(),
        source.format_selector.clone(),
        "-o".to_string(),
        output_template,
        "--progress-template".to_string(),
        "%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.fragment_index)s|%(progress.fragment_count)s".to_string(),
        "--print".to_string(),
        format!("before_dl:{}%(filename)s", FILEPATH_MARKER),
        "--print".to_string(),
        format!("after_move:{}%(filepath)s", FILEPATH_MARKER),
        "--no-simulate".to_string(),
        "--progress".to_string(),
        "--newline".to_string(),
        "--no-write-info-json".to_string(),
        "--no-write-subs".to_string(),
        "--no-write-thumbnail".to_string(),
        if job.is_playlist || job.playlist_index.is_some() {
            "--yes-playlist".to_string()
        } else {
            "--no-playlist".to_string()
        },
    ];
    append_output_encoding_args(&mut args);
    append_plugin_args(&mut args, runtime.ytdlp_plugin_dir.as_deref());
    append_download_item_args(&mut args, job.playlist_index);
    append_metadata_override_args(&mut args, &source);
    if job.task_type == TaskType::Video {
        args.push("--concurrent-fragments".to_string());
        args.push(job.video_fragment_concurrency.to_string());
        args.push("--embed-metadata".to_string());
        args.push("--embed-thumbnail".to_string());
    }

    if let Some(path) = runtime
        .ffmpeg_path
        .as_ref()
        .filter(|path| path.components().count() > 1)
    {
        args.push("--ffmpeg-location".to_string());
        args.push(path.to_string_lossy().to_string());
    }
    append_js_runtime_args(&mut args, runtime.deno_path.as_deref());
    if !job.proxy.is_empty() {
        args.push("--proxy".to_string());
        args.push(job.proxy.clone());
    }
    if let Some(cookie_path) = douyin_cookie_path.as_deref() {
        args.push("--cookies".to_string());
        args.push(cookie_path.to_string_lossy().to_string());
    } else if let Some(cookie_path) = job
        .browser_cookie_file
        .as_deref()
        .map(PathBuf::from)
        .filter(|path| path.is_file())
    {
        args.push("--cookies".to_string());
        args.push(cookie_path.to_string_lossy().to_string());
    } else if let Some(browser) = job.browser.as_deref() {
        args.push("--cookies-from-browser".to_string());
        args.push(browser.to_string());
    }
    args.push("--".to_string());
    args.push(source.url);

    let mut child = match hidden_command(&runtime.ytdlp_path)
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            return DownloadOutcome {
                success: false,
                cancelled: false,
                error: Some(format!("Failed to start yt-dlp: {}", error)),
            };
        }
    };

    let pid = child.id();
    if let Some(pid) = pid {
        active_processes
            .lock()
            .await
            .insert(job.task_id.clone(), pid);
    }

    if *cancelled.borrow() {
        if let Some(pid) = pid {
            let _ = terminate_process_tree(pid).await;
        }
    }

    let Some(stdout) = child.stdout.take() else {
        if let Some(pid) = pid {
            let _ = terminate_process_tree(pid).await;
        }
        return DownloadOutcome {
            success: false,
            cancelled: *cancelled.borrow(),
            error: Some("Failed to capture yt-dlp stdout".to_string()),
        };
    };
    let Some(stderr) = child.stderr.take() else {
        if let Some(pid) = pid {
            let _ = terminate_process_tree(pid).await;
        }
        return DownloadOutcome {
            success: false,
            cancelled: *cancelled.borrow(),
            error: Some("Failed to capture yt-dlp stderr".to_string()),
        };
    };

    let mut stdout_lines = BufReader::new(stdout).lines();
    let mut stderr_lines = BufReader::new(stderr).lines();
    let error_lines = Arc::new(Mutex::new(VecDeque::new()));

    let stderr_app = app.clone();
    let stderr_tasks = tasks.clone();
    let stderr_task_id = job.task_id.clone();
    let fragment_parallelism = job.video_fragment_concurrency;
    let stderr_errors = error_lines.clone();
    let stderr_handle = tauri::async_runtime::spawn(async move {
        while let Ok(Some(line)) = stderr_lines.next_line().await {
            if !process_output_line(
                &stderr_app,
                &stderr_tasks,
                &stderr_task_id,
                &line,
                fragment_parallelism,
            )
            .await
            {
                push_error_line(&stderr_errors, &line).await;
            }
        }
    });

    let mut was_cancelled = *cancelled.borrow();
    while !was_cancelled {
        tokio::select! {
            line = stdout_lines.next_line() => {
                match line {
                    Ok(Some(line)) => {
                        process_output_line(app, tasks, &job.task_id, &line, fragment_parallelism).await;
                    }
                    Ok(None) | Err(_) => break,
                }
            }
            result = cancelled.changed() => {
                if result.is_err() || *cancelled.borrow() {
                    was_cancelled = true;
                    if let Some(pid) = pid {
                        let _ = terminate_process_tree(pid).await;
                    }
                }
            }
        }
    }

    let status = child.wait().await;
    let _ = stderr_handle.await;
    active_processes.lock().await.remove(&job.task_id);

    let success = status.as_ref().is_ok_and(|status| status.success());
    let error = if success || was_cancelled {
        None
    } else {
        let lines = error_lines.lock().await;
        if lines.is_empty() {
            status
                .err()
                .map(|error| format!("Failed to wait for yt-dlp: {}", error))
        } else {
            Some(
                lines
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        }
    };

    DownloadOutcome {
        success,
        cancelled: was_cancelled || *cancelled.borrow(),
        error,
    }
}

async fn process_output_line(
    app: &AppHandle,
    tasks: &Arc<Mutex<HashMap<String, DownloadTask>>>,
    task_id: &str,
    line: &str,
    fragment_parallelism: u32,
) -> bool {
    if let Some(filepath) = extract_reported_filepath(line) {
        let mut tasks = tasks.lock().await;
        if let Some(task) = tasks.get_mut(task_id) {
            task.filepath = Some(filepath);
        }
        return true;
    }

    if let Some(mut progress) = parse_progress_line(line, task_id) {
        let mut tasks = tasks.lock().await;
        if let Some(task) = tasks.get_mut(task_id) {
            if task.status != TaskStatus::Downloading {
                return true;
            }
            if let Some(fragments) = progress.fragments.as_mut() {
                fragments.parallelism = fragment_parallelism;
            }
            task.fragments = progress.fragments;
            task.progress = monotonic_progress(task.progress, progress.percent);
            task.speed.clone_from(&progress.speed);
            task.eta.clone_from(&progress.eta);
            progress.percent = task.progress;
            let _ = app.emit("download-progress", progress);
        }
        return true;
    }

    false
}

fn extract_reported_filepath(line: &str) -> Option<String> {
    line.trim()
        .strip_prefix(FILEPATH_MARKER)
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(ToString::to_string)
}

fn find_file_by_title(download_path: &str, title: &str) -> Option<PathBuf> {
    std::fs::read_dir(download_path)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter(|path| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .is_some_and(|stem| stem == title)
        })
        .max_by_key(|path| {
            path.metadata()
                .and_then(|metadata| metadata.modified())
                .ok()
        })
}

async fn push_error_line(lines: &Arc<Mutex<VecDeque<String>>>, line: &str) {
    let line = line.trim();
    if line.is_empty() {
        return;
    }

    let mut lines = lines.lock().await;
    if lines.len() == MAX_ERROR_LINES {
        lines.pop_front();
    }
    lines.push_back(line.to_string());
}

async fn set_downloading(tasks: &Arc<Mutex<HashMap<String, DownloadTask>>>, task_id: &str) -> bool {
    let mut tasks = tasks.lock().await;
    let Some(task) = tasks.get_mut(task_id) else {
        return false;
    };
    if task.status == TaskStatus::Cancelled {
        return false;
    }
    task.status = TaskStatus::Downloading;
    true
}

async fn set_cancelled(
    tasks: &Arc<Mutex<HashMap<String, DownloadTask>>>,
    history_path: &Path,
    task_id: &str,
) {
    let mut tasks = tasks.lock().await;
    if let Some(task) = tasks.get_mut(task_id) {
        task.status = TaskStatus::Cancelled;
        task.speed.clear();
        task.eta.clear();
        let _ = persist_tasks_to_path(history_path, &tasks);
    }
}

async fn cleanup_task_runtime(
    active_processes: &Arc<Mutex<HashMap<String, u32>>>,
    cancel_senders: &Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
    task_id: &str,
) {
    active_processes.lock().await.remove(task_id);
    cancel_senders.lock().await.remove(task_id);
}

async fn take_active_process_ids(active_processes: &Arc<Mutex<HashMap<String, u32>>>) -> Vec<u32> {
    active_processes
        .lock()
        .await
        .drain()
        .map(|(_, pid)| pid)
        .collect()
}

async fn begin_parse_request(
    active_parse: &Arc<Mutex<Option<ActiveParse>>>,
    request_id: &str,
) -> Option<u32> {
    active_parse
        .lock()
        .await
        .replace(ActiveParse {
            request_id: request_id.to_string(),
            pid: None,
        })
        .and_then(|active| active.pid)
}

async fn clear_parse_process(active_parse: &Arc<Mutex<Option<ActiveParse>>>, request_id: &str) {
    let mut active_parse = active_parse.lock().await;
    if let Some(active) = active_parse
        .as_mut()
        .filter(|active| active.request_id == request_id)
    {
        active.pid = None;
    }
}

async fn finish_parse_request(active_parse: &Arc<Mutex<Option<ActiveParse>>>, request_id: &str) {
    let mut active_parse = active_parse.lock().await;
    if active_parse
        .as_ref()
        .is_some_and(|active| active.request_id == request_id)
    {
        active_parse.take();
    }
}

fn emit_progress(
    app: &AppHandle,
    task_id: &str,
    percent: f64,
    speed: &str,
    eta: &str,
    status: TaskStatus,
    filepath: Option<String>,
) {
    emit_progress_with_bytes(app, task_id, percent, speed, eta, 0, 0, status, filepath);
}

#[allow(clippy::too_many_arguments)]
fn emit_progress_with_bytes(
    app: &AppHandle,
    task_id: &str,
    percent: f64,
    speed: &str,
    eta: &str,
    downloaded_bytes: u64,
    total_bytes: u64,
    status: TaskStatus,
    filepath: Option<String>,
) {
    let _ = app.emit(
        "download-progress",
        DownloadProgress {
            task_id: task_id.to_string(),
            percent,
            speed: speed.to_string(),
            eta: eta.to_string(),
            downloaded_bytes,
            total_bytes,
            status,
            filepath,
            transfer_lanes: None,
            fragments: None,
        },
    );
}

async fn terminate_process_tree(pid: u32) -> Result<(), String> {
    #[cfg(windows)]
    let output = hidden_command("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .output()
        .await;

    #[cfg(not(windows))]
    let output = hidden_command("kill")
        .args(["-TERM", &pid.to_string()])
        .output()
        .await;

    let output = output.map_err(|error| format!("Failed to stop process: {}", error))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

async fn resolve_download_source(
    runtime: &DownloadRuntime,
    url: &str,
    format_id: &str,
    proxy: &str,
) -> Result<ResolvedDownloadSource, String> {
    if crate::zhihu::is_answer_url(url) {
        let answer = crate::zhihu::resolve_answer(runtime.deno_path.as_deref(), url, proxy).await?;
        let format = answer
            .select_format(format_id)
            .ok_or_else(|| "Zhihu returned no playable video formats".to_string())?;
        return Ok(ResolvedDownloadSource {
            url: format.url.clone(),
            format_selector: "b".to_string(),
            metadata_title: Some(answer.title),
            metadata_id: Some(answer.answer_id),
        });
    }

    Ok(ResolvedDownloadSource {
        url: url.to_string(),
        format_selector: resolve_format_selector(format_id, runtime.ffmpeg_path.is_some()),
        metadata_title: None,
        metadata_id: None,
    })
}

fn append_metadata_override_args(args: &mut Vec<String>, source: &ResolvedDownloadSource) {
    for (field, value) in [
        ("title", source.metadata_title.as_deref()),
        ("id", source.metadata_id.as_deref()),
    ] {
        let Some(value) = value else {
            continue;
        };
        args.push("--replace-in-metadata".to_string());
        args.push(field.to_string());
        args.push("(?s).+".to_string());
        args.push(value.replace('\\', "\\\\"));
    }
}

fn format_requires_ffmpeg(format_id: &str) -> bool {
    format_id.contains('+')
}

fn effective_quick_format(default_format: &str, ffmpeg_available: bool) -> String {
    let trimmed = default_format.trim();
    if trimmed.is_empty() || (!ffmpeg_available && format_requires_ffmpeg(trimmed)) {
        "best".to_string()
    } else {
        trimmed.to_string()
    }
}

fn is_youtube_single_watch_url(raw_url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw_url) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let is_youtube = host == "youtu.be" || host == "youtube.com" || host.ends_with(".youtube.com");
    if !is_youtube {
        return false;
    }
    host == "youtu.be"
        || (parsed.path() == "/watch" && parsed.query_pairs().any(|(k, v)| k == "v" && !v.is_empty()))
        || parsed.path().starts_with("/shorts/")
}

fn clean_group_title(title: &str) -> &str {
    let trimmed = title.trim();
    trimmed.strip_suffix(" (播放列表)").unwrap_or(trimmed).trim()
}

fn image_base_title(title: &str) -> &str {
    title
        .rsplit_once(" (图片 ")
        .filter(|(_, suffix)| suffix.ends_with(')') && suffix.contains('/'))
        .map(|(base, _)| base)
        .unwrap_or(title)
}

fn image_filename_template(template: &str, index: u32, playlist_count: u32) -> String {
    if playlist_count <= 1 {
        return template.to_string();
    }

    let width = playlist_count.to_string().len().max(2);
    let suffix = format!(" [图片 {index:0width$}]");
    match template.rfind(".%(ext)s") {
        Some(extension_start) => format!(
            "{}{}{}",
            &template[..extension_start],
            suffix,
            &template[extension_start..]
        ),
        None => format!("{template}{suffix}"),
    }
}

fn grouped_video_filename_template(template: &str, index: u32, total: u32) -> String {
    if total <= 1 {
        return template.to_string();
    }

    let width = total.to_string().len().max(2);
    let prefix = format!("{index:0width$} - ");
    match template.rfind(['/', '\\']) {
        Some(sep) => format!("{}{}{}", &template[..=sep], prefix, &template[sep + 1..]),
        None => format!("{prefix}{template}"),
    }
}

fn sanitize_folder_name(name: &str) -> String {
    let sanitized = sanitize_filename(name);
    let trimmed: String = sanitized.chars().take(80).collect();
    let trimmed = trimmed.trim_matches(|character| character == '.' || character == ' ');
    if trimmed.is_empty() || matches!(trimmed, "." | "..") {
        "合集".to_string()
    } else {
        trimmed.to_string()
    }
}

fn allocate_group_directory(download_path: &str, group_title: &str) -> Result<PathBuf, String> {
    let base_dir = PathBuf::from(download_path);
    std::fs::create_dir_all(&base_dir)
        .map_err(|error| format!("Failed to create download directory: {error}"))?;
    let folder_name = sanitize_folder_name(group_title);

    for suffix in 1..10_000_u32 {
        let candidate_name = if suffix == 1 {
            folder_name.clone()
        } else {
            format!("{folder_name} ({suffix})")
        };
        let candidate = base_dir.join(candidate_name);
        if !candidate.exists() {
            std::fs::create_dir_all(&candidate)
                .map_err(|error| format!("Failed to create group directory: {error}"))?;
            return Ok(candidate);
        }
        if candidate.is_dir()
            && std::fs::read_dir(&candidate)
                .ok()
                .and_then(|mut entries| entries.next())
                .is_none()
        {
            return Ok(candidate);
        }
    }
    Err("Could not allocate a unique download subfolder".to_string())
}

fn normalize_url_for_comparison(value: &str) -> String {
    let Ok(mut parsed) = url::Url::parse(value.trim()) else {
        return value.trim().trim_end_matches('/').to_string();
    };
    parsed.set_fragment(None);
    let normalized = parsed.to_string();
    normalized.trim_end_matches('/').to_string()
}

fn extract_entry_thumbnail(entry: &serde_json::Value) -> Option<String> {
    let direct = string_field(entry, "thumbnail").filter(|value| !value.trim().is_empty());
    if direct.is_some() {
        return normalize_thumbnail_url(direct);
    }
    let from_array = entry
        .get("thumbnails")
        .and_then(|value| value.as_array())
        .and_then(|items| {
            items
                .iter()
                .rev()
                .find_map(|item| string_field(item, "url").filter(|value| !value.trim().is_empty()))
        });
    normalize_thumbnail_url(from_array)
}

fn detect_entry_media_type(entry: &serde_json::Value) -> MediaType {
    let formats = parse_formats(entry);
    if string_field(entry, "media_type").as_deref() == Some("image")
        || formats
            .iter()
            .any(|format| format.format_note.as_deref() == Some("image"))
    {
        MediaType::Image
    } else {
        MediaType::Video
    }
}

fn resolve_entry_download_target(
    entry: &serde_json::Value,
    parent_playlist_url: &str,
) -> (String, bool) {
    let parent_normalized = normalize_url_for_comparison(parent_playlist_url);
    let entry_type = string_field(entry, "_type");
    let candidate = if matches!(entry_type.as_deref(), Some("url" | "url_transparent")) {
        string_field(entry, "url").or_else(|| string_field(entry, "webpage_url"))
    } else {
        string_field(entry, "webpage_url")
    };

    if let Some(candidate_url) = candidate.filter(|value| validate_media_url(value).is_ok()) {
        if normalize_url_for_comparison(&candidate_url) != parent_normalized {
            return (candidate_url, false);
        }
    }

    (parent_playlist_url.to_string(), true)
}

fn parse_flat_playlist_entries(
    json: &serde_json::Value,
    fallback_url: &str,
    fallback_title: Option<&str>,
    fallback_thumbnail: Option<&str>,
) -> FlatPlaylistInfo {
    let group_title = string_field(json, "title")
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            fallback_title
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(ToString::to_string)
        })
        .unwrap_or_else(|| fallback_url.to_string());
    let group_url = string_field(json, "webpage_url")
        .or_else(|| string_field(json, "original_url"))
        .filter(|value| validate_media_url(value).is_ok())
        .unwrap_or_else(|| fallback_url.to_string());
    let default_thumb = extract_entry_thumbnail(json)
        .or_else(|| normalize_thumbnail_url(fallback_thumbnail.map(ToString::to_string)));

    let mut entries = Vec::new();
    if let Some(raw_entries) = json.get("entries").and_then(|value| value.as_array()) {
        for (pos, entry) in raw_entries.iter().enumerate() {
            if !entry.is_object() {
                continue;
            }
            let index = entry
                .get("playlist_index")
                .and_then(|value| value.as_u64())
                .and_then(|value| u32::try_from(value).ok())
                .filter(|value| *value > 0)
                .unwrap_or((pos + 1) as u32);
            let title = string_field(entry, "title")
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| group_title.clone());
            let (url, use_playlist_item) = resolve_entry_download_target(entry, &group_url);
            let thumbnail = extract_entry_thumbnail(entry).or_else(|| default_thumb.clone());
            let media_type = detect_entry_media_type(entry);
            entries.push(PlaylistEntry {
                index,
                title,
                url,
                use_playlist_item,
                thumbnail,
                media_type,
            });
        }
    }

    FlatPlaylistInfo {
        title: group_title,
        url: group_url,
        entries,
    }
}

fn normalize_media_url(value: &str) -> String {
    let Ok(parsed) = url::Url::parse(value) else {
        return value.to_string();
    };
    let Some(host) = parsed.host_str() else {
        return value.to_string();
    };
    if host != "douyin.com" && !host.ends_with(".douyin.com") {
        return value.to_string();
    }

    let modal_id = parsed
        .query_pairs()
        .find(|(key, _)| key == "modal_id")
        .map(|(_, id)| id.into_owned());
    match modal_id {
        Some(id) if !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()) => {
            format!("https://www.douyin.com/video/{id}")
        }
        _ => value.to_string(),
    }
}

fn validate_media_url(value: &str) -> Result<(), String> {
    let url = url::Url::parse(value).map_err(|_| "Invalid media URL".to_string())?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err("Only HTTP and HTTPS media URLs are supported".to_string());
    }
    Ok(())
}

fn validate_browser(browser: &str) -> Result<(), String> {
    if matches!(browser, "chrome" | "edge" | "firefox") {
        Ok(())
    } else {
        Err("Unsupported browser selection".to_string())
    }
}

fn is_authentication_error(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    [
        "sign in",
        "login required",
        "log in",
        "authentication",
        "cookies-from-browser",
        "fresh cookies",
        "members-only",
        "age-restricted",
        "confirm you're not a bot",
    ]
    .iter()
    .any(|needle| message.contains(needle))
}

fn is_fresh_cookie_error(message: &str) -> bool {
    message.to_ascii_lowercase().contains("fresh cookies")
}

fn is_browser_cookie_error(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    message.contains("cookie database")
        && (message.contains("could not copy") || message.contains("could not access"))
}

fn is_browser_cookie_encryption_error(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    message.contains("failed to decrypt with dpapi") || message.contains("app-bound encryption")
}

fn is_drm_error(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    message.contains("drm")
        || message.contains("widevine")
        || message.contains("playready")
        || message.contains("fairplay")
}

fn classify_media_access_error(message: &str) -> Option<String> {
    if is_drm_error(message) {
        Some(format!(
            "{}This media is protected by DRM and cannot be downloaded",
            DRM_PROTECTED_MARKER
        ))
    } else if is_browser_cookie_encryption_error(message) {
        Some(format!(
            "{}The browser prevents direct cookie decryption",
            BROWSER_COOKIE_ENCRYPTED_MARKER
        ))
    } else if is_browser_cookie_error(message) {
        Some(format!(
            "{}The browser cookie database is unavailable",
            BROWSER_COOKIE_ERROR_MARKER
        ))
    } else if is_authentication_error(message) {
        Some(format!(
            "{}This media requires a browser login",
            AUTH_REQUIRED_MARKER
        ))
    } else {
        None
    }
}

fn resolve_format_selector(format_id: &str, ffmpeg_available: bool) -> String {
    match format_id {
        "best" if ffmpeg_available => "bv*+ba/b".to_string(),
        "best" => "b".to_string(),
        "bestvideo+bestaudio" => "bv+ba".to_string(),
        "bestaudio" => "ba".to_string(),
        _ => format_id.to_string(),
    }
}

fn resolve_final_status(success: bool, cancelled: bool) -> TaskStatus {
    if cancelled {
        TaskStatus::Cancelled
    } else if success {
        TaskStatus::Completed
    } else {
        TaskStatus::Failed
    }
}

fn parse_progress_line(line: &str, task_id: &str) -> Option<DownloadProgress> {
    let parts: Vec<&str> = line.trim().split('|').collect();
    if parts.len() < 3 {
        return None;
    }

    let number = |index: usize| parts.get(index)?.trim().parse::<u64>().ok();
    let fragments = number(5).map(|completed| FragmentProgress {
        completed,
        total: number(6).filter(|total| *total > 0 && *total >= completed),
        parallelism: 1,
    });
    let reported_percent = parts[0]
        .trim()
        .trim_end_matches('%')
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|percent| (0.0..=100.0).contains(percent));
    let fragment_percent = fragments
        .and_then(|progress| progress.total.map(|total| percentage(progress.completed, total)));
    let percent = fragment_percent
        .or(reported_percent)
        .or(fragments.map(|_| 0.0))?;

    let speed = normalize_progress_text(parts[1]);
    let eta = normalize_progress_text(parts[2]);
    let downloaded_bytes = number(3).unwrap_or(0);
    let total_bytes = number(4).unwrap_or(0);

    Some(DownloadProgress {
        task_id: task_id.to_string(),
        percent,
        speed,
        eta,
        downloaded_bytes,
        total_bytes,
        status: TaskStatus::Downloading,
        filepath: None,
        transfer_lanes: None,
        fragments,
    })
}

fn monotonic_progress(current: f64, incoming: f64) -> f64 {
    current.max(incoming)
}

fn normalize_progress_text(value: &str) -> String {
    let value = value.trim();
    let normalized = value.to_ascii_lowercase();
    if normalized.is_empty()
        || normalized == "na"
        || normalized == "n/a"
        || normalized.starts_with("unknown")
    {
        String::new()
    } else {
        value.to_string()
    }
}

fn video_info_from_zhihu(
    answer: crate::zhihu::ZhihuAnswer,
    webpage_url: &str,
    ffmpeg_available: bool,
) -> VideoInfo {
    let duration = answer
        .formats
        .iter()
        .filter_map(|format| format.duration)
        .max_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
    let formats = answer
        .formats
        .iter()
        .map(|format| VideoFormat {
            format_id: format!("zhihu-{}", format.quality),
            ext: format.ext.clone(),
            height: format.height,
            width: format.width,
            fps: format.fps,
            filesize: format.filesize,
            format_note: Some(format.quality.clone()),
            vcodec: Some("h264".to_string()),
            acodec: Some("aac".to_string()),
        })
        .collect();

    VideoInfo {
        id: answer.video_id,
        title: answer.title,
        duration,
        thumbnail: normalize_thumbnail_url(answer.thumbnail),
        uploader: answer.uploader,
        webpage_url: webpage_url.to_string(),
        playlist_url: None,
        playlist_title: None,
        formats,
        media_type: MediaType::Video,
        is_playlist: false,
        playlist_count: None,
        current_index: None,
        ffmpeg_available,
        browser_used: None,
        browser_cookie_file: None,
    }
}

fn parse_video_info(
    json: &serde_json::Value,
    fallback_url: &str,
    ffmpeg_available: bool,
    browser_used: Option<String>,
    browser_cookie_file: Option<String>,
) -> VideoInfo {
    let entries = json.get("entries").and_then(|value| value.as_array());
    let is_playlist =
        json.get("_type").and_then(|value| value.as_str()) == Some("playlist") || entries.is_some();
    let media = entries
        .and_then(|entries| entries.iter().find(|entry| entry.is_object()))
        .unwrap_or(json);

    let playlist_count = if is_playlist {
        json.get("playlist_count")
            .or_else(|| json.get("n_entries"))
            .and_then(|value| value.as_u64())
            .or_else(|| entries.map(|entries| entries.len() as u64))
            .map(|value| value as u32)
    } else {
        None
    };
    let playlist_url = is_playlist.then(|| {
        string_field(json, "webpage_url")
            .or_else(|| string_field(json, "original_url"))
            .unwrap_or_else(|| fallback_url.to_string())
    });
    let playlist_title = is_playlist
        .then(|| string_field(json, "title").unwrap_or_else(|| "Unknown playlist".to_string()));

    let formats = parse_formats(media);
    let media_type = if string_field(media, "media_type").as_deref() == Some("image")
        || formats
            .iter()
            .any(|format| format.format_note.as_deref() == Some("image"))
    {
        MediaType::Image
    } else {
        MediaType::Video
    };
    let current_index = (media_type == MediaType::Image).then(|| {
        media
            .get("playlist_index")
            .and_then(|value| value.as_u64())
            .map(|value| value as u32)
            .or_else(|| carousel_item_index(fallback_url))
            .unwrap_or(1)
    });

    VideoInfo {
        id: string_field(media, "id")
            .or_else(|| string_field(json, "id"))
            .unwrap_or_default(),
        title: string_field(media, "title")
            .or_else(|| string_field(json, "title"))
            .unwrap_or_else(|| "Unknown".to_string()),
        duration: if is_playlist {
            None
        } else {
            media.get("duration").and_then(|value| value.as_f64())
        },
        thumbnail: normalize_thumbnail_url(
            string_field(media, "thumbnail").or_else(|| string_field(json, "thumbnail")),
        ),
        uploader: string_field(media, "uploader").or_else(|| string_field(json, "uploader")),
        webpage_url: if is_playlist {
            string_field(media, "webpage_url").unwrap_or_else(|| fallback_url.to_string())
        } else {
            string_field(json, "webpage_url")
                .or_else(|| string_field(json, "original_url"))
                .or_else(|| string_field(media, "webpage_url"))
                .unwrap_or_else(|| fallback_url.to_string())
        },
        playlist_url,
        playlist_title,
        formats,
        media_type,
        is_playlist,
        playlist_count,
        current_index,
        ffmpeg_available,
        browser_used,
        browser_cookie_file,
    }
}

fn string_field(json: &serde_json::Value, field: &str) -> Option<String> {
    json.get(field)
        .and_then(|value| value.as_str())
        .map(ToString::to_string)
}

fn normalize_thumbnail_url(value: Option<String>) -> Option<String> {
    let value = value?;
    let Ok(mut parsed) = url::Url::parse(&value) else {
        return Some(value);
    };

    let host = parsed.host_str().unwrap_or_default();
    let is_https_capable_cdn = ["hdslb.com", "biliimg.com", "xhscdn.com"]
        .iter()
        .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")));

    if parsed.scheme() == "http" && is_https_capable_cdn {
        let _ = parsed.set_scheme("https");
        return Some(parsed.to_string());
    }

    Some(value)
}

fn parse_formats(json: &serde_json::Value) -> Vec<VideoFormat> {
    let mut formats = Vec::new();

    if let Some(items) = json.get("formats").and_then(|value| value.as_array()) {
        for item in items {
            let format_id = string_field(item, "format_id").unwrap_or_default();
            if format_id.is_empty() {
                continue;
            }

            formats.push(VideoFormat {
                format_id,
                ext: string_field(item, "ext").unwrap_or_default(),
                height: item
                    .get("height")
                    .and_then(|value| value.as_u64())
                    .map(|value| value as u32),
                width: item
                    .get("width")
                    .and_then(|value| value.as_u64())
                    .map(|value| value as u32),
                fps: item.get("fps").and_then(|value| value.as_f64()),
                filesize: item
                    .get("filesize")
                    .or_else(|| item.get("filesize_approx"))
                    .and_then(|value| value.as_u64()),
                format_note: string_field(item, "format_note"),
                vcodec: string_field(item, "vcodec"),
                acodec: string_field(item, "acodec"),
            });
        }
    }

    formats
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn download_task(status: TaskStatus) -> DownloadTask {
        DownloadTask {
            id: "task".to_string(),
            created_at: 1,
            completed_at: None,
            url: "https://example.com/video".to_string(),
            task_type: TaskType::Video,
            title: "Video".to_string(),
            format_id: "best".to_string(),
            is_playlist: false,
            playlist_index: None,
            playlist_count: None,
            group_id: None,
            group_title: None,
            group_url: None,
            group_dir: None,
            group_index: None,
            group_count: None,
            status,
            progress: 0.0,
            speed: String::new(),
            eta: String::new(),
            error: None,
            thumbnail: None,
            filepath: None,
            browser: None,
            browser_cookie_file: None,
            downloaded_bytes: 0,
            total_bytes: 0,
            transfer_lanes: None,
            fragments: None,
            temp_filepath: None,
            direct_file_validator: None,
            aria2_gid: None,
            torrent_engine: TorrentEngine::Aria2,
        }
    }

    #[test]
    fn download_details_read_legacy_file_metadata_and_keep_known_completion_time() {
        let directory =
            std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("Video.mp4");
        std::fs::write(&path, []).unwrap();
        let mut task = download_task(TaskStatus::Completed);
        task.filepath = Some(path.to_string_lossy().into_owned());

        let details = DownloadDetails::new(task.clone(), directory.to_str().unwrap());
        assert!(matches!(details.file_state, DownloadedFileState::Available));
        assert_eq!(details.extension.as_deref(), Some("mp4"));
        assert_eq!(details.size_bytes, Some(0));
        assert_eq!(details.completed_at, None);
        assert!(details.modified_at.is_some());

        std::fs::remove_dir_all(&directory).unwrap();
        task.completed_at = Some(2);
        let details = DownloadDetails::new(task, directory.to_str().unwrap());
        assert!(matches!(details.file_state, DownloadedFileState::Missing));
        assert_eq!(details.extension.as_deref(), Some("mp4"));
        assert_eq!(details.size_bytes, None);
        assert_eq!(details.completed_at, Some(2));
        assert_eq!(details.modified_at, None);
    }

    #[test]
    fn parses_progress_template_output() {
        let progress =
            parse_progress_line(" 45.2%|1.5MiB/s|00:32|12345678|27345678", "task").unwrap();

        assert_eq!(progress.task_id, "task");
        assert_eq!(progress.percent, 45.2);
        assert_eq!(progress.downloaded_bytes, 12_345_678);
        assert_eq!(progress.total_bytes, 27_345_678);
        assert_eq!(progress.filepath, None);
        assert!(progress.fragments.is_none());
    }

    #[test]
    fn parses_fragment_progress_without_a_byte_estimate() {
        let progress = parse_progress_line("NA|1.5MiB/s|NA|4096|NA|3|12", "task").unwrap();
        let fragments = progress.fragments.unwrap();
        assert_eq!(progress.percent, 25.0);
        assert_eq!(fragments.completed, 3);
        assert_eq!(fragments.total, Some(12));

        let live = parse_progress_line("NA|1.5MiB/s|NA|4096|NA|3|0", "task").unwrap();
        let fragments = live.fragments.unwrap();
        assert_eq!(fragments.completed, 3);
        assert_eq!(fragments.total, None);
    }

    #[test]
    fn keeps_video_progress_when_the_fragment_total_changes_or_a_new_stream_starts() {
        let lines = [
            "90%|NA|NA|100|110|4|10",
            "60%|NA|NA|100|170|4|20",
            "NA|NA|NA|NA|NA|1|0",
            "NA|NA|NA|100|NA|12|20",
        ];
        let mut overall = 0.0;
        for (line, (expected_progress, expected_completed)) in
            lines.into_iter().zip([(40.0, 4), (40.0, 4), (40.0, 1), (60.0, 12)])
        {
            let progress = parse_progress_line(line, "task").unwrap();
            overall = monotonic_progress(overall, progress.percent);
            assert_eq!(overall, expected_progress);
            assert_eq!(progress.fragments.unwrap().completed, expected_completed);
        }
    }

    #[test]
    fn download_progress_never_moves_backwards() {
        assert_eq!(monotonic_progress(64.0, 12.0), 64.0);
        assert_eq!(monotonic_progress(64.0, 80.0), 80.0);
    }

    #[test]
    fn sorts_tasks_by_creation_time_descending() {
        let mut older = download_task(TaskStatus::Completed);
        older.id = "older".to_string();
        older.created_at = 100;
        let mut newer = download_task(TaskStatus::Completed);
        newer.id = "newer".to_string();
        newer.created_at = 200;
        let mut tasks = vec![older, newer];

        sort_tasks_newest_first(&mut tasks);

        assert_eq!(
            tasks
                .iter()
                .map(|task| task.id.as_str())
                .collect::<Vec<_>>(),
            ["newer", "older"]
        );
    }

    #[test]
    fn hides_unknown_progress_details() {
        let progress =
            parse_progress_line("0.0%| Unknown B/s|Unknown|1024|419919494", "task").unwrap();

        assert_eq!(progress.percent, 0.0);
        assert!(progress.speed.is_empty());
        assert!(progress.eta.is_empty());
    }

    #[test]
    fn adds_explicit_deno_runtime_when_available() {
        let mut args = Vec::new();
        append_js_runtime_args(&mut args, Some(Path::new("/opt/deno")));
        assert_eq!(args, ["--js-runtimes", "deno:/opt/deno"]);

        let mut path_args = Vec::new();
        append_js_runtime_args(&mut path_args, Some(Path::new("deno")));
        assert_eq!(path_args, ["--js-runtimes", "deno"]);

        let mut missing_args = Vec::new();
        append_js_runtime_args(&mut missing_args, None);
        assert!(missing_args.is_empty());
    }

    #[test]
    fn forces_utf8_for_ytdlp_output() {
        let mut args = Vec::new();

        append_output_encoding_args(&mut args);

        assert_eq!(args, ["--encoding", "utf-8"]);
    }

    #[test]
    fn selects_the_requested_instagram_carousel_item_for_parsing() {
        let mut args = Vec::new();

        append_parse_item_args(
            &mut args,
            "https://www.instagram.com/p/DVC9w-nEm2o/?img_index=2",
        );

        assert_eq!(args, ["--playlist-items", "2"]);
    }

    #[test]
    fn defaults_regular_parsing_to_the_first_playlist_item() {
        let mut args = Vec::new();

        append_parse_item_args(&mut args, "https://example.com/playlist");

        assert_eq!(args, ["--playlist-end", "1"]);
    }

    #[test]
    fn adds_the_bundled_ytdlp_plugin_directory() {
        let plugin_dir = crate::sidecar::find_ytdlp_plugin_dir().unwrap();
        let mut args = Vec::new();

        append_plugin_args(&mut args, Some(&plugin_dir));

        assert_eq!(args[0], "--plugin-dirs");
        assert_eq!(Path::new(&args[1]), plugin_dir);
    }

    #[test]
    fn bundles_the_douyin_note_extractor() {
        let plugin_dir = crate::sidecar::find_ytdlp_plugin_dir().unwrap();
        let extractor = plugin_dir
            .join("superdownloader")
            .join("yt_dlp_plugins")
            .join("extractor")
            .join("superdownloader_douyin_note.py");

        assert!(extractor.is_file());
    }

    #[test]
    fn bundles_the_xiaohongshu_extractor() {
        let plugin_dir = crate::sidecar::find_ytdlp_plugin_dir().unwrap();
        let extractor = plugin_dir
            .join("superdownloader")
            .join("yt_dlp_plugins")
            .join("extractor")
            .join("superdownloader_xiaohongshu.py");

        assert!(extractor.is_file());
    }

    #[test]
    fn rejects_non_progress_output() {
        assert!(parse_progress_line("[download] Destination: video.mp4", "task").is_none());
        assert!(parse_progress_line("101%|1MiB/s|00:00", "task").is_none());
    }

    #[test]
    fn parses_playlist_envelope_and_first_entry_formats() {
        let json = json!({
            "_type": "playlist",
            "id": "playlist-id",
            "title": "Playlist",
            "playlist_count": 25,
            "webpage_url": "https://example.com/playlist",
            "entries": [{
                "id": "video-id",
                "title": "First video",
                "webpage_url": "https://example.com/watch/video-id",
                "thumbnail": "https://example.com/thumb.jpg",
                "formats": [{
                    "format_id": "18",
                    "ext": "mp4",
                    "height": 360,
                    "fps": 29.97,
                    "filesize_approx": 1024,
                    "vcodec": "h264",
                    "acodec": "aac"
                }]
            }]
        });

        let info = parse_video_info(&json, "fallback", true, None, None);

        assert!(info.is_playlist);
        assert_eq!(info.playlist_count, Some(25));
        assert_eq!(info.title, "First video");
        assert_eq!(info.webpage_url, "https://example.com/watch/video-id");
        assert_eq!(
            info.playlist_url.as_deref(),
            Some("https://example.com/playlist")
        );
        assert_eq!(info.playlist_title.as_deref(), Some("Playlist"));
        assert_eq!(info.formats.len(), 1);
        assert_eq!(info.formats[0].fps, Some(29.97));
        assert_eq!(info.formats[0].filesize, Some(1024));
        assert!(info.ffmpeg_available);
    }

    #[test]
    fn parses_instagram_image_media_and_current_carousel_index() {
        let json = json!({
            "_type": "playlist",
            "id": "post-id",
            "title": "Post by creator",
            "playlist_count": 2,
            "webpage_url": "https://www.instagram.com/p/post-id/?img_index=2",
            "entries": [{
                "id": "image-id",
                "title": "Image by creator",
                "media_type": "image",
                "playlist_index": 2,
                "thumbnail": "https://example.com/image.jpg",
                "formats": [{
                    "format_id": "image",
                    "ext": "jpg",
                    "format_note": "image",
                    "vcodec": "none",
                    "acodec": "none"
                }]
            }]
        });

        let info = parse_video_info(
            &json,
            "https://www.instagram.com/p/post-id/?img_index=2",
            true,
            None,
            None,
        );

        assert_eq!(info.media_type, MediaType::Image);
        assert_eq!(info.current_index, Some(2));
        assert_eq!(info.playlist_count, Some(2));
        assert_eq!(info.formats[0].format_id, "image");
    }

    #[test]
    fn parses_douyin_note_as_an_image_playlist() {
        let json = json!({
            "_type": "playlist",
            "id": "7673155319459126949",
            "title": "Douyin image note",
            "playlist_count": 2,
            "webpage_url": "https://www.douyin.com/note/7673155319459126949",
            "original_url": "https://v.douyin.com/Ky2agkKYp4E/",
            "entries": [{
                "id": "7673155319459126949_2",
                "title": "Douyin image note",
                "uploader": "Creator",
                "media_type": "image",
                "playlist_index": 2,
                "thumbnail": "https://example.com/douyin-2.webp",
                "formats": [{
                    "format_id": "image",
                    "ext": "webp",
                    "width": 1439,
                    "height": 3101,
                    "format_note": "image",
                    "vcodec": "none",
                    "acodec": "none"
                }]
            }]
        });

        let info = parse_video_info(&json, "https://v.douyin.com/Ky2agkKYp4E/", true, None, None);

        assert_eq!(info.media_type, MediaType::Image);
        assert_eq!(info.current_index, Some(2));
        assert_eq!(info.playlist_count, Some(2));
        assert_eq!(info.formats[0].ext, "webp");
        assert_eq!(info.formats[0].width, Some(1439));
        assert_eq!(info.formats[0].height, Some(3101));
        assert_eq!(
            info.playlist_url.as_deref(),
            Some("https://www.douyin.com/note/7673155319459126949")
        );
    }

    #[test]
    fn adds_an_index_to_a_single_carousel_download() {
        let mut args = Vec::new();

        append_download_item_args(&mut args, Some(2));

        assert_eq!(args, ["--playlist-items", "2"]);
    }

    #[test]
    fn parses_twitter_photo_url_index_for_carousel_preview() {
        assert_eq!(
            twitter_photo_index("https://x.com/GlitterPixely/status/2126336692827070811/photo/3"),
            Some(3)
        );
        assert_eq!(
            twitter_photo_index("https://twitter.com/user/statuses/12345/photo/2?s=20"),
            Some(2)
        );
        assert_eq!(
            twitter_photo_index("https://x.com/GlitterPixely/status/2126336692827070811?s=20"),
            None
        );
        assert_eq!(
            twitter_photo_index("https://x.com.evil.example/user/status/12345/photo/2"),
            None
        );

        let mut args = Vec::new();
        append_parse_item_args(
            &mut args,
            "https://x.com/GlitterPixely/status/2126336692827070811/photo/3",
        );
        assert_eq!(args, ["--playlist-items", "3"]);
    }

    #[test]
    fn parses_twitter_photo_gallery_as_an_image_playlist() {
        let json = serde_json::json!({
            "_type": "playlist",
            "id": "2126336692827070811",
            "title": "Glitter Gal - Back to these",
            "webpage_url": "https://x.com/GlitterPixely/status/2126336692827070811?s=20",
            "playlist_count": 9,
            "entries": [{
                "id": "2126336687043121152",
                "title": "Glitter Gal - Back to these",
                "webpage_url": "https://x.com/GlitterPixely/status/2126336692827070811?s=20",
                "media_type": "image",
                "playlist_index": 1,
                "thumbnail": "https://pbs.twimg.com/media/HYJD83gWEAAua8s.jpg?name=orig",
                "formats": [{
                    "format_id": "image",
                    "ext": "jpg",
                    "width": 1280,
                    "height": 3808,
                    "format_note": "image"
                }]
            }]
        });

        let info = parse_video_info(
            &json,
            "https://x.com/GlitterPixely/status/2126336692827070811?s=20",
            true,
            None,
            None,
        );

        assert_eq!(info.media_type, MediaType::Image);
        assert!(info.is_playlist);
        assert_eq!(info.playlist_count, Some(9));
        assert_eq!(info.current_index, Some(1));
        assert_eq!(info.formats[0].format_id, "image");
        assert_eq!(info.formats[0].width, Some(1280));
        assert_eq!(info.formats[0].height, Some(3808));
    }

    #[test]
    fn gives_carousel_images_unique_filenames() {
        assert_eq!(
            image_filename_template("%(title)s.%(ext)s", 2, 12),
            "%(title)s [图片 02].%(ext)s"
        );
        assert_eq!(
            image_filename_template("%(uploader)s/%(title)s", 2, 12),
            "%(uploader)s/%(title)s [图片 02]"
        );
        assert_eq!(
            image_filename_template("%(title)s.%(ext)s", 1, 1),
            "%(title)s.%(ext)s"
        );
    }

    #[test]
    fn extracts_final_filepath_marker() {
        assert_eq!(
            extract_reported_filepath("__SUPER_DOWNLOADER_FILE__C:\\Downloads\\video.mp4"),
            Some("C:\\Downloads\\video.mp4".to_string())
        );
    }

    #[test]
    fn recovers_existing_file_by_title() {
        let directory =
            std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let expected = directory.join("Video title.mp4");
        std::fs::write(&expected, b"media").unwrap();

        assert_eq!(
            find_file_by_title(directory.to_str().unwrap(), "Video title"),
            Some(expected.clone())
        );
        assert_eq!(
            find_file_by_title(directory.to_str().unwrap(), "Missing"),
            None
        );

        let emoji_expected = directory.join("CHEAF - What is my bro doing 😭.mp4");
        std::fs::write(&emoji_expected, b"media").unwrap();
        assert_eq!(
            find_file_by_title(
                directory.to_str().unwrap(),
                "CHEAF - What is my bro doing 😭"
            ),
            Some(emoji_expected)
        );

        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn persisted_tasks_survive_restart() {
        let directory =
            std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let history_path = directory.join("tasks.json");

        let mut tasks = HashMap::new();
        tasks.insert(
            "completed".to_string(),
            DownloadTask {
                id: "completed".to_string(),
                ..download_task(TaskStatus::Completed)
            },
        );
        tasks.insert(
            "active".to_string(),
            DownloadTask {
                id: "active".to_string(),
                ..download_task(TaskStatus::Downloading)
            },
        );

        persist_tasks_to_path(&history_path, &tasks).unwrap();
        let manager = DownloadManager::with_history_path(history_path);
        let restored = manager.tasks.blocking_lock();

        assert_eq!(restored.len(), 2);
        assert_eq!(restored["completed"].status, TaskStatus::Completed);
        assert_eq!(restored["active"].status, TaskStatus::Cancelled);

        drop(restored);
        drop(manager);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn cancellation_wins_over_process_exit_status() {
        assert_eq!(resolve_final_status(false, true), TaskStatus::Cancelled);
        assert_eq!(resolve_final_status(true, true), TaskStatus::Cancelled);
    }

    #[test]
    fn best_format_uses_merge_only_when_ffmpeg_is_available() {
        assert_eq!(resolve_format_selector("best", true), "bv*+ba/b");
        assert_eq!(resolve_format_selector("best", false), "b");
        assert_eq!(
            resolve_format_selector("bestvideo+bestaudio", true),
            "bv+ba"
        );
    }

    #[test]
    fn rejects_local_and_non_http_urls() {
        assert!(validate_media_url("file:///C:/secret.txt").is_err());
        assert!(validate_media_url("javascript:alert(1)").is_err());
        assert!(validate_media_url("https://example.com/video").is_ok());
    }

    #[test]
    fn validates_magnet_links_with_bit_torrent_info_hashes() {
        assert!(validate_magnet_url(
            "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=example"
        )
        .is_ok());
        assert!(validate_magnet_url("magnet:?dn=missing-hash").is_err());
        assert!(validate_magnet_url("https://example.com/file.torrent").is_err());
    }

    #[test]
    fn maps_qbittorrent_states_to_download_task_states() {
        let mut status = QbittorrentTaskStatus {
            name: "fixture".to_string(),
            state: "metaDL".to_string(),
            progress: 0.0,
            dlspeed: 0,
            downloaded: 0,
            size: 0,
            total_size: 0,
            content_path: Some(String::new()),
        };
        assert_eq!(qbittorrent_task_status(&status), TaskStatus::Pending);

        status.state = "stalledDL".to_string();
        assert_eq!(qbittorrent_task_status(&status), TaskStatus::Downloading);

        status.state = "pausedDL".to_string();
        assert_eq!(qbittorrent_task_status(&status), TaskStatus::Paused);

        status.state = "uploading".to_string();
        status.progress = 1.0;
        assert_eq!(qbittorrent_task_status(&status), TaskStatus::Completed);
    }

    #[test]
    fn normalizes_douyin_modal_url_to_video_url() {
        let url = "https://www.douyin.com/user/self?from_tab_name=main&modal_id=7654229713053499557&showTab=favorite_collection";

        assert_eq!(
            normalize_media_url(url),
            "https://www.douyin.com/video/7654229713053499557"
        );
    }

    #[test]
    fn creates_safe_direct_file_names_and_part_paths() {
        assert_eq!(
            sanitize_filename(" ../report:2026?.zip "),
            "_report_2026_.zip"
        );
        assert_eq!(
            filename_from_url("https://example.com/releases/app.exe?source=home"),
            "app.exe"
        );
        assert_eq!(filename_from_url("https://example.com/"), "download");
        assert_eq!(
            direct_part_path(Path::new("C:/Downloads/archive.zip")),
            PathBuf::from("C:/Downloads/archive.zip.superdownloader.part")
        );
        assert_eq!(suffixed_filename("archive.zip", 2), "archive (2).zip");
    }

    #[test]
    fn leaves_non_douyin_modal_url_unchanged() {
        let url = "https://example.com/watch?modal_id=7654229713053499557";

        assert_eq!(normalize_media_url(url), url);
    }

    #[test]
    fn leaves_invalid_douyin_modal_id_unchanged() {
        let url = "https://www.douyin.com/user/self?modal_id=not-a-video-id";

        assert_eq!(normalize_media_url(url), url);
    }

    #[test]
    fn maps_zhihu_answer_metadata_to_downloadable_video_info() {
        let url = "https://www.zhihu.com/question/641916009/answer/2062868869061021729";
        let answer = crate::zhihu::ZhihuAnswer {
            answer_id: "2062868869061021729".to_string(),
            video_id: "2062868830582485823".to_string(),
            title: "AI question".to_string(),
            uploader: Some("ZLKCJNB".to_string()),
            thumbnail: Some("https://pic.zhimg.com/cover.jpg".to_string()),
            formats: vec![crate::zhihu::ZhihuFormat {
                quality: "HD".to_string(),
                url: "https://video.example/hd.mp4".to_string(),
                ext: "mp4".to_string(),
                width: Some(720),
                height: Some(1280),
                fps: Some(30.0),
                filesize: Some(2_620_742),
                duration: Some(28.398),
                bitrate: Some(738.0),
            }],
        };

        let info = video_info_from_zhihu(answer, url, true);

        assert_eq!(info.webpage_url, url);
        assert_eq!(info.title, "AI question");
        assert_eq!(info.formats[0].format_id, "zhihu-HD");
        assert_eq!(info.formats[0].height, Some(1280));
    }

    #[test]
    fn retries_recorded_zhihu_tls_eof_failure() {
        let zhihu_url = "https://www.zhihu.com/question/641916009/answer/2062868869061021729";
        let error = "ERROR: [generic] video.mp4: Unable to download webpage: EOF occurred in violation of protocol (_ssl.c:1007) (caused by SSLError('EOF occurred in violation of protocol (_ssl.c:1007)'))";

        assert!(is_retryable_zhihu_download_error(zhihu_url, error));
        assert!(!is_retryable_zhihu_download_error(
            "https://www.youtube.com/watch?v=example",
            error
        ));
        assert!(!is_retryable_zhihu_download_error(
            zhihu_url,
            "ERROR: Unsupported URL"
        ));
    }

    #[test]
    fn classifies_authentication_and_drm_errors() {
        assert!(is_authentication_error("Please sign in to continue"));
        assert!(is_authentication_error("LOGIN REQUIRED"));
        assert!(is_authentication_error(
            "ERROR: [Douyin] 7662458032990807443: Fresh cookies (not necessarily logged in) are needed"
        ));
        assert!(!is_authentication_error("Video unavailable"));
        assert!(is_drm_error("This video uses Widevine DRM"));
        assert!(!is_drm_error("Video unavailable"));
        assert!(classify_media_access_error("Sign in to confirm your age")
            .unwrap()
            .starts_with(AUTH_REQUIRED_MARKER));
        assert!(classify_media_access_error(
            "ERROR: Could not copy Chrome cookie database. See https://github.com/yt-dlp/yt-dlp/issues/7271 for more info"
        )
        .unwrap()
        .starts_with(BROWSER_COOKIE_ERROR_MARKER));
        assert!(classify_media_access_error(
            "ERROR: Failed to decrypt with DPAPI. See https://github.com/yt-dlp/yt-dlp/issues/10927"
        )
        .unwrap()
        .starts_with(BROWSER_COOKIE_ENCRYPTED_MARKER));
        assert!(is_fresh_cookie_error(
            "ERROR: [Douyin] Fresh cookies (not necessarily logged in) are needed"
        ));
        assert!(validate_browser("chrome").is_ok());
        assert!(validate_browser("edge").is_ok());
        assert!(validate_browser("firefox").is_ok());
    }

    #[test]
    fn upgrades_bilibili_thumbnail_to_https() {
        let thumbnail = normalize_thumbnail_url(Some(
            "http://i1.hdslb.com/bfs/archive/cover.jpg".to_string(),
        ));

        assert_eq!(
            thumbnail.as_deref(),
            Some("https://i1.hdslb.com/bfs/archive/cover.jpg")
        );
        assert_eq!(
            normalize_thumbnail_url(Some("http://example.com/cover.jpg".to_string())).as_deref(),
            Some("http://example.com/cover.jpg")
        );
    }

    #[test]
    fn upgrades_xiaohongshu_thumbnail_to_https() {
        let thumbnail = normalize_thumbnail_url(Some(
            "http://sns-webpic-qc.xhscdn.com/20260726/cover.jpg".to_string(),
        ));

        assert_eq!(
            thumbnail.as_deref(),
            Some("https://sns-webpic-qc.xhscdn.com/20260726/cover.jpg")
        );
    }

    #[tokio::test]
    async fn queued_download_can_be_cancelled_before_acquiring_a_slot() {
        let limiter = Arc::new(DownloadLimiter::new(1));
        let (_first_sender, mut first_cancelled) = watch::channel(false);
        assert!(limiter.acquire(&mut first_cancelled).await);

        let limiter_clone = limiter.clone();
        let (second_sender, mut second_cancelled) = watch::channel(false);
        let queued =
            tokio::spawn(async move { limiter_clone.acquire(&mut second_cancelled).await });

        tokio::task::yield_now().await;
        second_sender.send(true).unwrap();

        assert!(!queued.await.unwrap());
        limiter.release().await;
    }

    #[tokio::test]
    async fn removes_only_terminal_tasks() {
        let directory =
            std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        let manager = DownloadManager::with_history_path(directory.join("tasks.json"));
        manager
            .tasks
            .lock()
            .await
            .insert("task".to_string(), download_task(TaskStatus::Completed));

        assert!(manager.remove_task("task").await.is_ok());
        assert!(!manager.tasks.lock().await.contains_key("task"));

        manager
            .tasks
            .lock()
            .await
            .insert("task".to_string(), download_task(TaskStatus::Downloading));
        assert!(manager.remove_task("task").await.is_err());
        assert!(manager.tasks.lock().await.contains_key("task"));

        drop(manager);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn clears_terminal_history_and_persists_active_tasks() {
        let directory =
            std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        let history_path = directory.join("tasks.json");
        let manager = DownloadManager::with_history_path(history_path.clone());
        {
            let mut tasks = manager.tasks.lock().await;
            for (id, status) in [
                ("completed", TaskStatus::Completed),
                ("failed", TaskStatus::Failed),
                ("cancelled", TaskStatus::Cancelled),
                ("downloading", TaskStatus::Downloading),
                ("paused", TaskStatus::Paused),
            ] {
                let mut task = download_task(status);
                task.id = id.to_string();
                tasks.insert(id.to_string(), task);
            }
        }

        let removed = manager.clear_history().await.unwrap();

        assert_eq!(removed, 3);
        let tasks = manager.tasks.lock().await;
        assert_eq!(tasks.len(), 2);
        assert!(tasks.contains_key("downloading"));
        assert!(tasks.contains_key("paused"));
        drop(tasks);
        let persisted = load_tasks_from_path(&history_path);
        assert_eq!(persisted.len(), 2);
        assert!(persisted.contains_key("downloading"));
        assert!(persisted.contains_key("paused"));

        drop(manager);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn clears_only_invalid_records_and_preserves_downloaded_files() {
        let directory =
            std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let history_path = directory.join("tasks.json");
        let media_path = directory.join("keep.mp4");
        std::fs::write(&media_path, b"existing download").unwrap();
        let manager = DownloadManager::with_history_path(history_path.clone());
        {
            let mut tasks = manager.tasks.lock().await;
            for (id, status) in [
                ("failed", TaskStatus::Failed),
                ("cancelled", TaskStatus::Cancelled),
                ("missing", TaskStatus::Completed),
                ("completed", TaskStatus::Completed),
                ("pending", TaskStatus::Pending),
                ("downloading", TaskStatus::Downloading),
                ("paused", TaskStatus::Paused),
            ] {
                let mut task = download_task(status);
                task.id = id.to_string();
                task.filepath = Some(media_path.to_string_lossy().into_owned());
                if id == "missing" {
                    task.task_type = TaskType::File;
                    task.filepath =
                        Some(directory.join("missing.zip").to_string_lossy().into_owned());
                }
                tasks.insert(id.to_string(), task);
            }
        }

        let mut removed = manager.clear_invalid_records().await.unwrap();
        removed.sort();
        assert_eq!(removed, ["cancelled", "failed", "missing"]);
        let persisted = load_tasks_from_path(&history_path);
        assert_eq!(persisted.len(), 4);
        for id in ["completed", "pending", "downloading", "paused"] {
            assert!(manager.tasks.lock().await.contains_key(id));
            assert!(persisted.contains_key(id));
        }
        assert_eq!(std::fs::read(&media_path).unwrap(), b"existing download");
        assert!(manager.clear_invalid_records().await.unwrap().is_empty());

        drop(manager);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn rechecks_restored_files_before_clearing_records() {
        let directory =
            std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let media_path = directory.join("restored.zip");
        let manager = DownloadManager::with_history_path(directory.join("tasks.json"));
        let mut task = download_task(TaskStatus::Completed);
        task.task_type = TaskType::File;
        task.filepath = Some(media_path.to_string_lossy().into_owned());
        assert!(completed_file_missing(&task, directory.to_str().unwrap()));
        manager
            .tasks
            .lock()
            .await
            .insert("restored".to_string(), task);
        std::fs::write(&media_path, b"restored download").unwrap();

        assert!(manager.clear_invalid_records().await.unwrap().is_empty());
        assert!(manager.tasks.lock().await.contains_key("restored"));

        drop(manager);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn task_availability_preserves_recoverable_videos_and_torrent_directories() {
        let directory =
            std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("recoverable.mp4"), b"video").unwrap();
        let mut video = download_task(TaskStatus::Completed);
        video.title = "recoverable".into();
        video.filepath = None;
        let record = TaskRecord::new(video, directory.to_str().unwrap());
        let json = serde_json::to_value(record).unwrap();
        assert_eq!(json["file_missing"], false);
        assert_eq!(json["status"], "Completed");
        assert!(json.get("task").is_none());

        let mut torrent = download_task(TaskStatus::Completed);
        torrent.task_type = TaskType::Torrent;
        torrent.filepath = Some(directory.to_string_lossy().into_owned());
        assert!(!completed_file_missing(
            &torrent,
            directory.to_str().unwrap()
        ));
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn restores_invalid_records_when_cleanup_cannot_be_saved() {
        let directory =
            std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let blocker = directory.join("not-a-directory");
        std::fs::write(&blocker, b"block persistence").unwrap();
        let manager = DownloadManager::with_history_path(blocker.join("tasks.json"));
        manager
            .tasks
            .lock()
            .await
            .insert("failed".to_string(), download_task(TaskStatus::Failed));

        assert!(manager.clear_invalid_records().await.is_err());
        assert!(manager.tasks.lock().await.contains_key("failed"));

        drop(manager);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn drains_active_processes_for_shutdown() {
        let active_processes = Arc::new(Mutex::new(HashMap::from([
            ("first".to_string(), 101),
            ("second".to_string(), 202),
        ])));

        let mut pids = take_active_process_ids(&active_processes).await;
        pids.sort_unstable();

        assert_eq!(pids, [101, 202]);
        assert!(active_processes.lock().await.is_empty());
    }

    #[tokio::test]
    async fn follows_magnet_metadata_to_the_content_task() {
        let directory =
            std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let history_path = directory.join("tasks.json");
        let mut task = download_task(TaskStatus::Pending);
        task.task_type = TaskType::Torrent;
        task.aria2_gid = Some("metadata-gid".to_string());
        let tasks = Arc::new(Mutex::new(HashMap::from([("task".to_string(), task)])));
        let aria_status = Aria2TaskStatus {
            status: "complete".to_string(),
            total_length: 212,
            completed_length: 212,
            download_speed: 0,
            error_message: String::new(),
            followed_by: vec!["content-gid".to_string()],
            files: Vec::new(),
            bittorrent: Some(crate::aria2::Aria2BitTorrent {
                info: Some(crate::aria2::Aria2BitTorrentInfo {
                    name: "fixture.bin".to_string(),
                }),
            }),
        };

        let snapshot =
            apply_torrent_status(&tasks, &history_path, "task", "metadata-gid", aria_status)
                .await
                .unwrap();

        assert_eq!(snapshot.status, TaskStatus::Pending);
        let task = tasks.lock().await;
        assert_eq!(task["task"].aria2_gid.as_deref(), Some("content-gid"));
        assert_eq!(task["task"].status, TaskStatus::Pending);
        drop(task);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn newer_parse_request_owns_the_active_process_slot() {
        let active_parse = Arc::new(Mutex::new(None));

        assert_eq!(begin_parse_request(&active_parse, "first").await, None);
        active_parse.lock().await.as_mut().unwrap().pid = Some(101);
        assert_eq!(
            begin_parse_request(&active_parse, "second").await,
            Some(101)
        );
        active_parse.lock().await.as_mut().unwrap().pid = Some(202);

        clear_parse_process(&active_parse, "first").await;
        assert_eq!(active_parse.lock().await.as_ref().unwrap().pid, Some(202));

        finish_parse_request(&active_parse, "first").await;
        assert_eq!(
            active_parse.lock().await.as_ref().unwrap().request_id,
            "second"
        );

        finish_parse_request(&active_parse, "second").await;
        assert!(active_parse.lock().await.is_none());
    }

    #[test]
    fn allocates_unique_sanitized_group_subfolders() {
        let root = std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();

        let first = allocate_group_directory(root.to_str().unwrap(), "  合集:测试/视频?  ").unwrap();
        assert!(first.is_dir());
        assert_eq!(first.file_name().unwrap().to_str().unwrap(), "合集_测试_视频_");

        // Reuses an empty directory with the same name.
        let reused = allocate_group_directory(root.to_str().unwrap(), "合集:测试/视频?").unwrap();
        assert_eq!(reused, first);

        // Allocates a suffixed directory once the first folder has files.
        std::fs::write(first.join("01 - a.mp4"), b"media").unwrap();
        let second = allocate_group_directory(root.to_str().unwrap(), "合集:测试/视频?").unwrap();
        assert_eq!(
            second.file_name().unwrap().to_str().unwrap(),
            "合集_测试_视频_ (2)"
        );
        assert!(second.is_dir());

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn formats_grouped_video_and_image_filenames_without_collisions() {
        assert_eq!(
            grouped_video_filename_template("%(title)s.%(ext)s", 2, 12),
            "02 - %(title)s.%(ext)s"
        );
        assert_eq!(
            grouped_video_filename_template("%(uploader)s/%(title)s.%(ext)s", 7, 120),
            "%(uploader)s/007 - %(title)s.%(ext)s"
        );
        assert_eq!(
            image_filename_template("%(title)s.%(ext)s", 5, 105),
            "%(title)s [图片 005].%(ext)s"
        );
    }

    #[test]
    fn parses_flat_playlist_entries_for_youtube_and_mixed_carousels() {
        let youtube = json!({
            "_type": "playlist",
            "title": "Demo Playlist",
            "webpage_url": "https://www.youtube.com/playlist?list=PL123",
            "entries": [
                {
                    "_type": "url",
                    "id": "vid1",
                    "title": "Episode 1",
                    "url": "https://www.youtube.com/watch?v=vid1",
                    "thumbnails": [
                        {"url": "https://i.ytimg.com/vi/vid1/default.jpg"},
                        {"url": "https://i.ytimg.com/vi/vid1/hqdefault.jpg"}
                    ]
                },
                null,
                {
                    "_type": "url",
                    "id": "vid3",
                    "title": "Episode 3",
                    "url": "https://www.youtube.com/watch?v=vid3"
                }
            ]
        });

        let parsed_yt = parse_flat_playlist_entries(
            &youtube,
            "https://www.youtube.com/playlist?list=PL123",
            None,
            Some("https://example.com/fallback.jpg"),
        );
        assert_eq!(parsed_yt.title, "Demo Playlist");
        assert_eq!(parsed_yt.entries.len(), 2);
        assert_eq!(parsed_yt.entries[0].index, 1);
        assert_eq!(parsed_yt.entries[0].url, "https://www.youtube.com/watch?v=vid1");
        assert!(!parsed_yt.entries[0].use_playlist_item);
        assert_eq!(
            parsed_yt.entries[0].thumbnail.as_deref(),
            Some("https://i.ytimg.com/vi/vid1/hqdefault.jpg")
        );
        assert_eq!(parsed_yt.entries[1].index, 3);
        assert_eq!(
            parsed_yt.entries[1].thumbnail.as_deref(),
            Some("https://example.com/fallback.jpg")
        );

        let carousel = json!({
            "_type": "playlist",
            "title": "Mixed Post",
            "webpage_url": "https://www.instagram.com/p/abc/",
            "entries": [
                {
                    "id": "abc_1",
                    "title": "Mixed Post",
                    "webpage_url": "https://www.instagram.com/p/abc/",
                    "media_type": "image",
                    "thumbnail": "https://cdn.example.com/1.jpg",
                    "formats": [{"format_id": "image", "ext": "jpg", "format_note": "image"}]
                },
                {
                    "id": "abc_2",
                    "title": "Mixed Post",
                    "webpage_url": "https://www.instagram.com/p/abc/",
                    "thumbnail": "https://cdn.example.com/2.jpg",
                    "formats": [{"format_id": "18", "ext": "mp4", "vcodec": "h264", "acodec": "aac"}]
                }
            ]
        });

        let parsed_carousel = parse_flat_playlist_entries(
            &carousel,
            "https://www.instagram.com/p/abc/",
            None,
            None,
        );
        assert_eq!(parsed_carousel.entries.len(), 2);
        assert!(parsed_carousel.entries[0].use_playlist_item);
        assert_eq!(parsed_carousel.entries[0].media_type, MediaType::Image);
        assert!(parsed_carousel.entries[1].use_playlist_item);
        assert_eq!(parsed_carousel.entries[1].media_type, MediaType::Video);
    }

    #[tokio::test]
    async fn manages_group_folder_targets_and_group_removal() {
        let root = std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        let group_dir = root.join("My Group");
        std::fs::create_dir_all(&group_dir).unwrap();
        let history_path = root.join("tasks.json");
        let manager = DownloadManager::with_history_path(history_path.clone());

        {
            let mut tasks = manager.tasks.lock().await;
            let mut first = download_task(TaskStatus::Completed);
            first.id = "g-1".to_string();
            first.group_id = Some("group-1".to_string());
            first.group_dir = Some(group_dir.to_string_lossy().to_string());
            first.group_index = Some(1);
            let mut second = download_task(TaskStatus::Downloading);
            second.id = "g-2".to_string();
            second.group_id = Some("group-1".to_string());
            second.group_dir = Some(group_dir.to_string_lossy().to_string());
            second.group_index = Some(2);
            tasks.insert(first.id.clone(), first);
            tasks.insert(second.id.clone(), second);
        }

        let target = manager.open_group_folder_target("group-1").await.unwrap();
        assert!(matches!(target, GroupFolderTarget::Directory(_)));
        assert!(manager.remove_group("group-1").await.is_err());

        manager
            .tasks
            .lock()
            .await
            .get_mut("g-2")
            .unwrap()
            .status = TaskStatus::Failed;
        assert_eq!(manager.remove_group("group-1").await.unwrap(), 2);
        assert!(manager.tasks.lock().await.is_empty());

        drop(manager);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn validates_and_deduplicates_x_direct_media_items_only() {
        let items = vec![
            DirectMediaItem {
                url: "https://pbs.twimg.com/media/Abc123?format=jpg&name=orig".to_string(),
                filename: Some("alice-1-img1.jpg".to_string()),
                media_type: Some("image".to_string()),
                thumbnail: Some("https://pbs.twimg.com/media/Abc123?format=jpg&name=small".to_string()),
            },
            DirectMediaItem {
                url: "https://pbs.twimg.com/media/Abc123?format=jpg&name=orig".to_string(),
                filename: Some("dup.jpg".to_string()),
                media_type: Some("image".to_string()),
                thumbnail: None,
            },
            DirectMediaItem {
                url: "https://video.twimg.com/tweet_video/Gif99.mp4".to_string(),
                filename: Some("alice-1-gif2.mp4".to_string()),
                media_type: Some("gif".to_string()),
                thumbnail: Some("https://evil.example/thumb.jpg".to_string()),
            },
        ];

        let validated = validate_direct_media_items(&items).unwrap();
        assert_eq!(validated.len(), 2);
        assert_eq!(validated[0].filename.as_deref(), Some("alice-1-img1.jpg"));
        assert!(validated[0].thumbnail.is_some());
        assert_eq!(validated[1].media_type.as_deref(), Some("gif"));
        assert!(validated[1].thumbnail.is_none());

        assert!(validate_direct_media_items(&[]).is_err());
        assert!(validate_direct_media_items(&[DirectMediaItem {
            url: "http://pbs.twimg.com/media/Abc123?format=jpg&name=orig".to_string(),
            filename: None,
            media_type: None,
            thumbnail: None,
        }])
        .is_err());
        assert!(validate_direct_media_items(&[DirectMediaItem {
            url: "https://evil.example/media/Abc123.jpg".to_string(),
            filename: None,
            media_type: None,
            thumbnail: None,
        }])
        .is_err());

        let mut direct_image_task = download_task(TaskStatus::Pending);
        direct_image_task.task_type = TaskType::Image;
        direct_image_task.format_id = "direct".to_string();
        assert!(is_direct_transfer_task(&direct_image_task));
    }
}
