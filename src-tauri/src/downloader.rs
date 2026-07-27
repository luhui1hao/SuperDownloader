use crate::task_store::{load_tasks_from_path, persist_tasks_to_path, task_history_path};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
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
    pub is_playlist: bool,
    pub playlist_count: Option<u32>,
    pub ffmpeg_available: bool,
    pub browser_used: Option<String>,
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadTask {
    pub id: String,
    #[serde(default)]
    pub created_at: u64,
    pub url: String,
    pub title: String,
    pub format_id: String,
    #[serde(default)]
    pub is_playlist: bool,
    pub status: TaskStatus,
    pub progress: f64,
    pub speed: String,
    pub eta: String,
    pub error: Option<String>,
    pub thumbnail: Option<String>,
    pub filepath: Option<String>,
    #[serde(default)]
    pub browser: Option<String>,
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
    active_parse: Arc<Mutex<Option<ActiveParse>>>,
    cancel_senders: Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
    limiter: Arc<DownloadLimiter>,
    ytdlp_gate: Arc<RwLock<()>>,
    runtime: DownloadRuntime,
    history_path: PathBuf,
}

#[derive(Clone)]
struct DownloadRuntime {
    ytdlp_path: PathBuf,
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
    format_id: String,
    is_playlist: bool,
    download_path: String,
    filename_template: String,
    proxy: String,
    browser: Option<String>,
}

struct DownloadOutcome {
    success: bool,
    cancelled: bool,
    error: Option<String>,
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
            active_parse: Arc::new(Mutex::new(None)),
            cancel_senders: Arc::new(Mutex::new(HashMap::new())),
            limiter: Arc::new(DownloadLimiter::new(initial_limit)),
            ytdlp_gate: Arc::new(RwLock::new(())),
            runtime: DownloadRuntime {
                ytdlp_path: crate::sidecar::find_ytdlp(),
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

        let mut tasks = self.tasks.lock().await;
        for task in tasks.values_mut() {
            if matches!(
                task.status,
                TaskStatus::Pending | TaskStatus::Downloading | TaskStatus::Paused
            ) {
                task.status = TaskStatus::Cancelled;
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

        let staged =
            crate::sidecar::stage_file(&self.runtime.ytdlp_path, &self.runtime.ytdlp_path)?;
        let output = hidden_command(&staged)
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
            .parse_url_for_request(request_id, &url, proxy, browser)
            .await;
        finish_parse_request(&self.active_parse, request_id).await;
        result
    }

    async fn parse_url_for_request(
        &self,
        request_id: &str,
        url: &str,
        proxy: &str,
        browser: Option<&str>,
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
        let mut output = self
            .video_info_output(
                request_id,
                url,
                proxy,
                initial_douyin_cookie_path
                    .as_deref()
                    .map(CookieSource::File),
            )
            .await?;
        let mut browser_used = None;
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
        ))
    }

    async fn video_info_output(
        &self,
        request_id: &str,
        url: &str,
        proxy: &str,
        cookie_source: Option<CookieSource<'_>>,
    ) -> Result<std::process::Output, String> {
        let mut args = vec![
            "--dump-single-json".to_string(),
            "--no-download".to_string(),
            "--no-warnings".to_string(),
            "--playlist-end".to_string(),
            "1".to_string(),
        ];
        append_output_encoding_args(&mut args);
        if !proxy.is_empty() {
            args.push("--proxy".to_string());
            args.push(proxy.to_string());
        }
        append_js_runtime_args(&mut args, self.runtime.deno_path.as_deref());
        append_cookie_args(&mut args, cookie_source);
        args.push("--".to_string());
        args.push(url.to_string());

        let child = {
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
        };

        let output = child.wait_with_output().await.map_err(|error| {
            format!(
                "Failed to wait for yt-dlp ({}): {}",
                self.runtime.ytdlp_path.display(),
                error
            )
        })?;
        clear_parse_process(&self.active_parse, request_id).await;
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
        format_id: &str,
        is_playlist: bool,
        download_path: &str,
        filename_template: &str,
        proxy: &str,
        max_concurrent: u32,
    ) -> Result<String, String> {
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

        self.limiter.set_limit(max_concurrent).await;

        let task_id = uuid::Uuid::new_v4().to_string();
        let task = DownloadTask {
            id: task_id.clone(),
            created_at: unix_timestamp_millis(),
            url: url.clone(),
            title: title
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| url.clone()),
            format_id: format_id.to_string(),
            is_playlist,
            status: TaskStatus::Pending,
            progress: 0.0,
            speed: String::new(),
            eta: String::new(),
            error: None,
            thumbnail,
            filepath: None,
            browser: browser.clone(),
        };

        let (cancel_sender, cancel_receiver) = watch::channel(false);
        {
            let mut tasks = self.tasks.lock().await;
            tasks.insert(task_id.clone(), task.clone());
            if let Err(error) = persist_tasks_to_path(&self.history_path, &tasks) {
                tasks.remove(&task_id);
                return Err(error);
            }
        }
        self.cancel_senders
            .lock()
            .await
            .insert(task_id.clone(), cancel_sender);
        let _ = app.emit("download-task-added", task);

        let job = DownloadJob {
            task_id: task_id.clone(),
            url,
            format_id: format_id.to_string(),
            is_playlist,
            download_path: download_path.to_string(),
            filename_template: filename_template.to_string(),
            proxy: proxy.to_string(),
            browser,
        };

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

        Ok(task_id)
    }

    pub async fn cancel_download(&self, app: &AppHandle, task_id: &str) -> Result<(), String> {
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
        if let Some(filepath) = find_file_by_title(&config.download_path, &task.title) {
            return Ok(filepath);
        }

        let source =
            resolve_download_source(&self.runtime, &task.url, &task.format_id, &config.proxy)
                .await?;

        let output_template = PathBuf::from(&config.download_path)
            .join(&config.filename_template)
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
            if task.is_playlist {
                "--yes-playlist".to_string()
            } else {
                "--no-playlist".to_string()
            },
        ];
        append_output_encoding_args(&mut args);
        append_metadata_override_args(&mut args, &source);
        if !config.proxy.is_empty() {
            args.push("--proxy".to_string());
            args.push(config.proxy);
        }
        append_js_runtime_args(&mut args, self.runtime.deno_path.as_deref());
        if let Some(cookie_path) = crate::douyin_cookies::existing_cookie_file(&task.url) {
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
            task.speed.clear();
            task.eta.clear();
            if final_status == TaskStatus::Completed {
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
        "%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s".to_string(),
        "--print".to_string(),
        format!("before_dl:{}%(filename)s", FILEPATH_MARKER),
        "--print".to_string(),
        format!("after_move:{}%(filepath)s", FILEPATH_MARKER),
        "--no-simulate".to_string(),
        "--progress".to_string(),
        "--newline".to_string(),
        "--embed-metadata".to_string(),
        "--embed-thumbnail".to_string(),
        "--no-write-info-json".to_string(),
        "--no-write-subs".to_string(),
        "--no-write-thumbnail".to_string(),
        if job.is_playlist {
            "--yes-playlist".to_string()
        } else {
            "--no-playlist".to_string()
        },
    ];
    append_output_encoding_args(&mut args);
    append_metadata_override_args(&mut args, &source);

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
    let stderr_errors = error_lines.clone();
    let stderr_handle = tauri::async_runtime::spawn(async move {
        while let Ok(Some(line)) = stderr_lines.next_line().await {
            if !process_output_line(&stderr_app, &stderr_tasks, &stderr_task_id, &line).await {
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
                        process_output_line(app, tasks, &job.task_id, &line).await;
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
) -> bool {
    if let Some(filepath) = extract_reported_filepath(line) {
        let mut tasks = tasks.lock().await;
        if let Some(task) = tasks.get_mut(task_id) {
            task.filepath = Some(filepath);
        }
        return true;
    }

    if let Some(mut progress) = parse_progress_line(line, task_id) {
        {
            let mut tasks = tasks.lock().await;
            if let Some(task) = tasks.get_mut(task_id) {
                if task.status == TaskStatus::Cancelled {
                    return true;
                }
                task.progress = monotonic_progress(task.progress, progress.percent);
                task.speed = progress.speed.clone();
                task.eta = progress.eta.clone();
                progress.percent = task.progress;
            }
        }
        let _ = app.emit("download-progress", progress);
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
    let _ = app.emit(
        "download-progress",
        DownloadProgress {
            task_id: task_id.to_string(),
            percent,
            speed: speed.to_string(),
            eta: eta.to_string(),
            downloaded_bytes: 0,
            total_bytes: 0,
            status,
            filepath,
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
    if matches!(browser, "chrome" | "edge") {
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

    let percent = parts[0]
        .trim()
        .trim_end_matches('%')
        .trim()
        .parse::<f64>()
        .ok()?;
    if !(0.0..=100.0).contains(&percent) {
        return None;
    }

    let speed = normalize_progress_text(parts[1]);
    let eta = normalize_progress_text(parts[2]);
    let downloaded_bytes = parts
        .get(3)
        .and_then(|value| value.trim().parse::<u64>().ok())
        .unwrap_or(0);
    let total_bytes = parts
        .get(4)
        .and_then(|value| value.trim().parse::<u64>().ok())
        .unwrap_or(0);

    Some(DownloadProgress {
        task_id: task_id.to_string(),
        percent,
        speed,
        eta,
        downloaded_bytes,
        total_bytes,
        status: TaskStatus::Downloading,
        filepath: None,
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
        is_playlist: false,
        playlist_count: None,
        ffmpeg_available,
        browser_used: None,
    }
}

fn parse_video_info(
    json: &serde_json::Value,
    fallback_url: &str,
    ffmpeg_available: bool,
    browser_used: Option<String>,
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
        formats: parse_formats(media),
        is_playlist,
        playlist_count,
        ffmpeg_available,
        browser_used,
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
            url: "https://example.com/video".to_string(),
            title: "Video".to_string(),
            format_id: "best".to_string(),
            is_playlist: false,
            status,
            progress: 0.0,
            speed: String::new(),
            eta: String::new(),
            error: None,
            thumbnail: None,
            filepath: None,
            browser: None,
        }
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

        let info = parse_video_info(&json, "fallback", true, None);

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
    fn normalizes_douyin_modal_url_to_video_url() {
        let url = "https://www.douyin.com/user/self?from_tab_name=main&modal_id=7654229713053499557&showTab=favorite_collection";

        assert_eq!(
            normalize_media_url(url),
            "https://www.douyin.com/video/7654229713053499557"
        );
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
        assert!(validate_browser("firefox").is_err());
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
}
