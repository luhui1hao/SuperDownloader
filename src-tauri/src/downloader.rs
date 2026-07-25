use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{watch, Mutex};

const FILEPATH_MARKER: &str = "__SUPER_DOWNLOADER_FILE__";
const MAX_ERROR_LINES: usize = 8;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn hidden_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

fn hidden_std_command(program: impl AsRef<OsStr>) -> std::process::Command {
    let mut command = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn task_history_path() -> PathBuf {
    crate::config::AppConfig::config_path().with_file_name("tasks.json")
}

fn persist_tasks_to_path(path: &Path, tasks: &HashMap<String, DownloadTask>) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Failed to create task history directory: {}", error))?;
    }
    let content = serde_json::to_vec_pretty(tasks)
        .map_err(|error| format!("Failed to serialize task history: {}", error))?;
    std::fs::write(path, content).map_err(|error| format!("Failed to save task history: {}", error))
}

fn load_tasks_from_path(path: &Path) -> HashMap<String, DownloadTask> {
    let Ok(content) = std::fs::read(path) else {
        return HashMap::new();
    };
    let Ok(mut tasks) = serde_json::from_slice::<HashMap<String, DownloadTask>>(&content) else {
        return HashMap::new();
    };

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

    tasks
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
    pub formats: Vec<VideoFormat>,
    pub is_playlist: bool,
    pub playlist_count: Option<u32>,
    pub ffmpeg_available: bool,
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
    cancel_senders: Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
    limiter: Arc<DownloadLimiter>,
    ytdlp_path: PathBuf,
    ffmpeg_path: Option<PathBuf>,
    history_path: PathBuf,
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
}

struct DownloadOutcome {
    success: bool,
    cancelled: bool,
    error: Option<String>,
}

fn find_ytdlp() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join("yt-dlp.exe");
            if candidate.exists() {
                return candidate;
            }

            let candidate = dir
                .join("sidecars")
                .join("yt-dlp-x86_64-pc-windows-msvc.exe");
            if candidate.exists() {
                return candidate;
            }
        }
    }

    let dev_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("sidecars")
        .join("yt-dlp-x86_64-pc-windows-msvc.exe");
    if dev_path.exists() {
        return dev_path;
    }

    PathBuf::from("yt-dlp")
}

fn find_ffmpeg() -> Option<PathBuf> {
    let binary_name = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [
                dir.join(binary_name),
                dir.join("sidecars").join(binary_name),
                dir.join("sidecars")
                    .join("ffmpeg-x86_64-pc-windows-msvc.exe"),
            ] {
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
    }

    let sidecars = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("sidecars");
    for candidate in [
        sidecars.join(binary_name),
        sidecars.join("ffmpeg-x86_64-pc-windows-msvc.exe"),
    ] {
        if candidate.exists() {
            return Some(candidate);
        }
    }

    let available_on_path = hidden_std_command("ffmpeg")
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false);

    available_on_path.then(|| PathBuf::from("ffmpeg"))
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
            cancel_senders: Arc::new(Mutex::new(HashMap::new())),
            limiter: Arc::new(DownloadLimiter::new(initial_limit)),
            ytdlp_path: find_ytdlp(),
            ffmpeg_path: find_ffmpeg(),
            history_path,
        }
    }

    pub async fn set_max_concurrent(&self, limit: u32) {
        self.limiter.set_limit(limit).await;
    }

    pub async fn parse_url(
        &self,
        _app: &AppHandle,
        url: &str,
        proxy: &str,
    ) -> Result<VideoInfo, String> {
        validate_media_url(url)?;

        let mut args = vec![
            "--dump-single-json".to_string(),
            "--no-download".to_string(),
            "--no-warnings".to_string(),
            "--playlist-end".to_string(),
            "1".to_string(),
        ];
        if !proxy.is_empty() {
            args.push("--proxy".to_string());
            args.push(proxy.to_string());
        }
        args.push("--".to_string());
        args.push(url.to_string());

        let output = hidden_command(&self.ytdlp_path)
            .args(&args)
            .output()
            .await
            .map_err(|e| {
                format!(
                    "Failed to run yt-dlp ({}): {}",
                    self.ytdlp_path.display(),
                    e
                )
            })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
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

        Ok(parse_video_info(&json, url, self.ffmpeg_path.is_some()))
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn start_download(
        &self,
        app: &AppHandle,
        url: &str,
        title: Option<String>,
        thumbnail: Option<String>,
        format_id: &str,
        is_playlist: bool,
        download_path: &str,
        filename_template: &str,
        proxy: &str,
        max_concurrent: u32,
    ) -> Result<String, String> {
        validate_media_url(url)?;
        if format_requires_ffmpeg(format_id) && self.ffmpeg_path.is_none() {
            return Err(
                "FFmpeg was not found. Install FFmpeg before using merged formats.".to_string(),
            );
        }

        self.limiter.set_limit(max_concurrent).await;

        let task_id = uuid::Uuid::new_v4().to_string();
        let task = DownloadTask {
            id: task_id.clone(),
            url: url.to_string(),
            title: title
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| url.to_string()),
            format_id: format_id.to_string(),
            is_playlist,
            status: TaskStatus::Pending,
            progress: 0.0,
            speed: String::new(),
            eta: String::new(),
            error: None,
            thumbnail,
            filepath: None,
        };

        let (cancel_sender, cancel_receiver) = watch::channel(false);
        {
            let mut tasks = self.tasks.lock().await;
            tasks.insert(task_id.clone(), task);
            if let Err(error) = persist_tasks_to_path(&self.history_path, &tasks) {
                tasks.remove(&task_id);
                return Err(error);
            }
        }
        self.cancel_senders
            .lock()
            .await
            .insert(task_id.clone(), cancel_sender);

        let job = DownloadJob {
            task_id: task_id.clone(),
            url: url.to_string(),
            format_id: format_id.to_string(),
            is_playlist,
            download_path: download_path.to_string(),
            filename_template: filename_template.to_string(),
            proxy: proxy.to_string(),
        };

        tauri::async_runtime::spawn(run_download(
            app.clone(),
            self.tasks.clone(),
            self.active_processes.clone(),
            self.cancel_senders.clone(),
            self.limiter.clone(),
            self.ytdlp_path.clone(),
            self.ffmpeg_path.clone(),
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

        let filepath = match task.filepath.as_deref() {
            Some(filepath) => PathBuf::from(filepath),
            None => self.resolve_existing_filepath(&task).await?,
        };
        let filepath = std::fs::canonicalize(&filepath)
            .map_err(|error| format!("Downloaded file is no longer available: {}", error))?;

        if task.filepath.is_none() {
            let mut tasks = self.tasks.lock().await;
            if let Some(task) = tasks.get_mut(task_id) {
                task.filepath = Some(filepath.to_string_lossy().to_string());
            }
            persist_tasks_to_path(&self.history_path, &tasks)?;
        }

        Ok(filepath)
    }

    async fn resolve_existing_filepath(&self, task: &DownloadTask) -> Result<PathBuf, String> {
        let config = crate::config::AppConfig::load();
        if let Some(filepath) = find_file_by_title(&config.download_path, &task.title) {
            return Ok(filepath);
        }

        let output_template = PathBuf::from(&config.download_path)
            .join(&config.filename_template)
            .to_string_lossy()
            .to_string();
        let mut args = vec![
            "-f".to_string(),
            resolve_format_selector(&task.format_id, self.ffmpeg_path.is_some()),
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
        if !config.proxy.is_empty() {
            args.push("--proxy".to_string());
            args.push(config.proxy);
        }
        args.push("--".to_string());
        args.push(task.url.clone());

        let output = hidden_command(&self.ytdlp_path)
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
    ytdlp_path: PathBuf,
    ffmpeg_path: Option<PathBuf>,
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

    let outcome = execute_download(
        &app,
        &tasks,
        &active_processes,
        &ytdlp_path,
        ffmpeg_path.as_ref(),
        &job,
        &mut cancelled,
    )
    .await;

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

async fn execute_download(
    app: &AppHandle,
    tasks: &Arc<Mutex<HashMap<String, DownloadTask>>>,
    active_processes: &Arc<Mutex<HashMap<String, u32>>>,
    ytdlp_path: &PathBuf,
    ffmpeg_path: Option<&PathBuf>,
    job: &DownloadJob,
    cancelled: &mut watch::Receiver<bool>,
) -> DownloadOutcome {
    let output_template = PathBuf::from(&job.download_path)
        .join(&job.filename_template)
        .to_string_lossy()
        .to_string();

    let resolved_format = resolve_format_selector(&job.format_id, ffmpeg_path.is_some());
    let mut args = vec![
        "-f".to_string(),
        resolved_format,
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
        if job.is_playlist {
            "--yes-playlist".to_string()
        } else {
            "--no-playlist".to_string()
        },
    ];

    if let Some(path) = ffmpeg_path.filter(|path| path.components().count() > 1) {
        args.push("--ffmpeg-location".to_string());
        args.push(path.to_string_lossy().to_string());
    }
    if !job.proxy.is_empty() {
        args.push("--proxy".to_string());
        args.push(job.proxy.clone());
    }
    args.push("--".to_string());
    args.push(job.url.clone());

    let mut child = match hidden_command(ytdlp_path)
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

    if let Some(progress) = parse_progress_line(line, task_id) {
        {
            let mut tasks = tasks.lock().await;
            if let Some(task) = tasks.get_mut(task_id) {
                if task.status == TaskStatus::Cancelled {
                    return true;
                }
                task.progress = progress.percent;
                task.speed = progress.speed.clone();
                task.eta = progress.eta.clone();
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

fn format_requires_ffmpeg(format_id: &str) -> bool {
    format_id.contains('+')
}

fn validate_media_url(value: &str) -> Result<(), String> {
    let url = url::Url::parse(value).map_err(|_| "Invalid media URL".to_string())?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err("Only HTTP and HTTPS media URLs are supported".to_string());
    }
    Ok(())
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

    let speed = parts[1].trim().to_string();
    let eta = parts[2].trim().to_string();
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

fn parse_video_info(
    json: &serde_json::Value,
    fallback_url: &str,
    ffmpeg_available: bool,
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

    VideoInfo {
        id: string_field(json, "id")
            .or_else(|| string_field(media, "id"))
            .unwrap_or_default(),
        title: string_field(json, "title")
            .or_else(|| string_field(media, "title"))
            .unwrap_or_else(|| "Unknown".to_string()),
        duration: if is_playlist {
            None
        } else {
            media.get("duration").and_then(|value| value.as_f64())
        },
        thumbnail: normalize_thumbnail_url(
            string_field(json, "thumbnail").or_else(|| string_field(media, "thumbnail")),
        ),
        uploader: string_field(json, "uploader").or_else(|| string_field(media, "uploader")),
        webpage_url: string_field(json, "webpage_url")
            .or_else(|| string_field(json, "original_url"))
            .or_else(|| string_field(media, "webpage_url"))
            .unwrap_or_else(|| fallback_url.to_string()),
        formats: parse_formats(media),
        is_playlist,
        playlist_count,
        ffmpeg_available,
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
    let is_bilibili_cdn = host == "hdslb.com"
        || host.ends_with(".hdslb.com")
        || host == "biliimg.com"
        || host.ends_with(".biliimg.com");

    if parsed.scheme() == "http" && is_bilibili_cdn {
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

        let info = parse_video_info(&json, "fallback", true);

        assert!(info.is_playlist);
        assert_eq!(info.playlist_count, Some(25));
        assert_eq!(info.title, "Playlist");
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
}
