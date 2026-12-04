use crate::config::AppConfig;
use crate::downloader::{
    sort_tasks_newest_first, DownloadDetails, DownloadManager, GroupFolderTarget, TaskRecord,
    TaskStatus, TaskType, VideoInfo,
};
use std::path::Path;
use tauri::State;
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
pub async fn setup_chrome_session_bridge(
    browser: Option<String>,
    app: tauri::AppHandle,
) -> Result<crate::browser_session_bridge::BridgeSetup, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::browser_session_bridge::setup(&app, browser.as_deref())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn reveal_browser_extension_dir(app: tauri::AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::browser_session_bridge::reveal_extension_folder(&app)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn consume_pending_browser_url(
    app: tauri::AppHandle,
) -> Option<crate::extension_ipc::BrowserUrlRequest> {
    use tauri::Manager;
    app.try_state::<crate::extension_ipc::ExtensionIpcState>()
        .and_then(|state| state.consume_pending())
}

#[tauri::command]
pub async fn parse_url(
    url: String,
    request_id: String,
    browser: Option<String>,
    cookie_file: Option<String>,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<VideoInfo, String> {
    let mut config = AppConfig::load();
    let selected_browser = browser
        .as_deref()
        .or((!config.preferred_browser.is_empty()).then_some(config.preferred_browser.as_str()));
    let info = manager
        .parse_url(
            &app,
            &request_id,
            &url,
            &config.proxy,
            selected_browser,
            cookie_file.as_deref().map(Path::new),
        )
        .await?;
    if let Some(browser) = browser {
        config.preferred_browser = browser;
        config.save()?;
    }
    Ok(info)
}

#[tauri::command]
pub async fn cancel_parse(
    request_id: String,
    manager: State<'_, DownloadManager>,
) -> Result<(), String> {
    manager.cancel_parse(Some(&request_id)).await;
    Ok(())
}

#[tauri::command]
pub async fn update_ytdlp(manager: State<'_, DownloadManager>) -> Result<String, String> {
    manager.update_ytdlp().await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn start_download(
    url: String,
    format_id: String,
    title: Option<String>,
    thumbnail: Option<String>,
    browser: Option<String>,
    browser_cookie_file: Option<String>,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<String, String> {
    let config = AppConfig::load();
    config.validate()?;
    std::fs::create_dir_all(&config.download_path)
        .map_err(|error| format!("Failed to create download directory: {}", error))?;

    manager
        .start_download(
            &app,
            &url,
            title,
            thumbnail,
            browser,
            browser_cookie_file,
            &format_id,
            false,
            &config,
        )
        .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn start_batch_download(
    url: String,
    format_id: String,
    title: Option<String>,
    thumbnail: Option<String>,
    browser: Option<String>,
    browser_cookie_file: Option<String>,
    playlist_count: Option<u32>,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<Vec<String>, String> {
    let config = AppConfig::load();
    config.validate()?;
    std::fs::create_dir_all(&config.download_path)
        .map_err(|error| format!("Failed to create download directory: {}", error))?;

    manager
        .start_batch_download(
            &app,
            &url,
            title,
            thumbnail,
            browser,
            browser_cookie_file,
            &format_id,
            playlist_count,
            &config,
        )
        .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn start_image_download(
    url: String,
    title: Option<String>,
    thumbnail: Option<String>,
    browser: Option<String>,
    browser_cookie_file: Option<String>,
    current_index: u32,
    playlist_count: u32,
    all: bool,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<Vec<String>, String> {
    let config = AppConfig::load();
    config.validate()?;
    std::fs::create_dir_all(&config.download_path)
        .map_err(|error| format!("Failed to create download directory: {error}"))?;

    manager
        .start_image_download(
            &app,
            &url,
            title,
            thumbnail,
            browser,
            browser_cookie_file,
            current_index,
            playlist_count,
            all,
            &config.download_path,
            &config.filename_template,
            &config.proxy,
            config.max_concurrent,
            config.video_fragment_concurrency,
        )
        .await
}

#[tauri::command]
pub async fn start_file_download(
    url: String,
    filename: Option<String>,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<String, String> {
    let config = AppConfig::load();
    config.validate()?;
    std::fs::create_dir_all(&config.download_path)
        .map_err(|error| format!("Failed to create download directory: {error}"))?;

    manager
        .start_file_download(
            &app,
            &url,
            filename,
            &config.download_path,
            &config.proxy,
            config.max_concurrent,
            config.file_download_concurrency,
        )
        .await
}

#[tauri::command]
pub async fn start_torrent_download(
    magnet: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<String, String> {
    let config = AppConfig::load();
    config.validate()?;
    std::fs::create_dir_all(&config.download_path)
        .map_err(|error| format!("Failed to create download directory: {error}"))?;
    manager
        .start_torrent_download(&app, &magnet, &config.download_path, &config.proxy)
        .await
}

#[tauri::command]
pub async fn retry_download(
    task_id: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<String, String> {
    let config = AppConfig::load();
    config.validate()?;
    std::fs::create_dir_all(&config.download_path)
        .map_err(|error| format!("Failed to create download directory: {}", error))?;

    let original_task = {
        let tasks = manager.tasks.lock().await;
        match tasks.get(&task_id) {
            Some(task) => task.clone(),
            None => return Err("Task not found".to_string()),
        }
    };

    if crate::downloader::is_direct_transfer_task(&original_task) {
        if original_task.status == crate::downloader::TaskStatus::Completed {
            if original_task.task_type == TaskType::File {
                let new_task_id = manager
                    .start_file_download(
                        &app,
                        &original_task.url,
                        Some(original_task.title),
                        &config.download_path,
                        &config.proxy,
                        config.max_concurrent,
                        config.file_download_concurrency,
                    )
                    .await?;
                manager.remove_task(&task_id).await?;
                return Ok(new_task_id);
            }
            let item = crate::downloader::DirectMediaItem {
                url: original_task.url.clone(),
                filename: original_task
                    .filepath
                    .as_deref()
                    .and_then(|path| std::path::Path::new(path).file_name())
                    .and_then(|name| name.to_str())
                    .map(str::to_string),
                media_type: Some(
                    if original_task.task_type == TaskType::Image {
                        "image".to_string()
                    } else {
                        "gif".to_string()
                    },
                ),
                thumbnail: original_task.thumbnail.clone(),
            };
            let new_ids = manager
                .start_direct_media_download(
                    &app,
                    original_task
                        .group_url
                        .as_deref()
                        .unwrap_or(&original_task.url),
                    Some(original_task.title),
                    vec![item],
                    &config,
                )
                .await?;
            manager.remove_task(&task_id).await?;
            return Ok(new_ids.into_iter().next().unwrap_or(task_id));
        }
        manager
            .retry_file_download(
                &app,
                &task_id,
                &config.proxy,
                config.file_download_concurrency,
            )
            .await?;
        return Ok(task_id);
    }

    if original_task.task_type == TaskType::Torrent {
        if original_task.status == crate::downloader::TaskStatus::Completed {
            return Err("Completed BitTorrent tasks must be added again".to_string());
        }
        manager
            .resume_torrent_download(&app, &task_id, &config.download_path, &config.proxy)
            .await?;
        return Ok(task_id);
    }

    let new_task_id = manager
        .retry_media_task(&app, original_task, &config)
        .await?;

    manager.remove_task(&task_id).await?;
    Ok(new_task_id)
}

#[tauri::command]
pub async fn pause_file_download(
    task_id: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    manager.pause_file_download(&app, &task_id).await
}

#[tauri::command]
pub async fn resume_file_download(
    task_id: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let config = AppConfig::load();
    config.validate()?;
    manager
        .resume_file_download(
            &app,
            &task_id,
            &config.proxy,
            config.file_download_concurrency,
        )
        .await
}

#[tauri::command]
pub async fn cancel_file_download(
    task_id: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    manager.cancel_file_download(&app, &task_id).await
}

#[tauri::command]
pub async fn pause_torrent_download(
    task_id: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    manager.pause_torrent_download(&app, &task_id).await
}

#[tauri::command]
pub async fn resume_torrent_download(
    task_id: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let config = AppConfig::load();
    config.validate()?;
    manager
        .resume_torrent_download(&app, &task_id, &config.download_path, &config.proxy)
        .await
}

#[tauri::command]
pub async fn cancel_torrent_download(
    task_id: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    manager.cancel_torrent_download(&app, &task_id).await
}

#[tauri::command]
pub async fn show_qbittorrent(manager: State<'_, DownloadManager>) -> Result<(), String> {
    manager.show_qbittorrent().await
}

#[tauri::command]
pub async fn cancel_download(
    task_id: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    manager.cancel_download(&app, &task_id).await
}

#[tauri::command]
pub async fn get_tasks(manager: State<'_, DownloadManager>) -> Result<Vec<TaskRecord>, String> {
    let mut tasks = {
        let tasks = manager.tasks.lock().await;
        tasks.values().cloned().collect::<Vec<_>>()
    };
    sort_tasks_newest_first(&mut tasks);
    let download_path = AppConfig::load().download_path;
    tauri::async_runtime::spawn_blocking(move || {
        tasks
            .into_iter()
            .map(|task| TaskRecord::new(task, &download_path))
            .collect()
    })
    .await
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn get_download_details(
    task_id: String,
    manager: State<'_, DownloadManager>,
) -> Result<DownloadDetails, String> {
    let task = {
        let tasks = manager.tasks.lock().await;
        let task = tasks.get(&task_id).ok_or("找不到该下载记录")?;
        if task.status != TaskStatus::Completed {
            return Err("下载完成后才能查看文件详情".to_string());
        }
        task.clone()
    };
    tauri::async_runtime::spawn_blocking(move || {
        DownloadDetails::new(task, &AppConfig::load().download_path)
    })
    .await
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn open_download(
    task_id: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let filepath = manager.completed_filepath(&task_id).await?;
    app.opener()
        .open_path(filepath.to_string_lossy().to_string(), None::<String>)
        .map_err(|error| format!("Failed to open downloaded file: {}", error))
}

#[tauri::command]
pub async fn reveal_download(
    task_id: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let filepath = manager.completed_filepath(&task_id).await?;
    app.opener()
        .reveal_item_in_dir(filepath)
        .map_err(|error| format!("Failed to reveal downloaded file: {}", error))
}

#[tauri::command]
pub async fn remove_task(
    task_id: String,
    manager: State<'_, DownloadManager>,
) -> Result<(), String> {
    manager.remove_task(&task_id).await
}

#[tauri::command]
pub async fn open_group_folder(
    group_id: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    match manager.open_group_folder_target(&group_id).await? {
        GroupFolderTarget::Directory(path) => app
            .opener()
            .open_path(path.to_string_lossy().to_string(), None::<String>)
            .map_err(|error| format!("Failed to open group folder: {error}")),
        GroupFolderTarget::File(path) => app
            .opener()
            .reveal_item_in_dir(path)
            .map_err(|error| format!("Failed to reveal group file: {error}")),
    }
}

#[tauri::command]
pub async fn cancel_group(
    group_id: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<usize, String> {
    manager.cancel_group(&app, &group_id).await
}

#[tauri::command]
pub async fn remove_group(
    group_id: String,
    manager: State<'_, DownloadManager>,
) -> Result<usize, String> {
    manager.remove_group(&group_id).await
}

#[tauri::command]
pub async fn retry_group_failed(
    group_id: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<Vec<String>, String> {
    let config = AppConfig::load();
    config.validate()?;
    std::fs::create_dir_all(&config.download_path)
        .map_err(|error| format!("Failed to create download directory: {error}"))?;
    manager.retry_group_failed(&app, &group_id, &config).await
}

#[tauri::command]
pub async fn clear_history(manager: State<'_, DownloadManager>) -> Result<usize, String> {
    manager.clear_history().await
}

#[tauri::command]
pub async fn clear_invalid_records(
    manager: State<'_, DownloadManager>,
) -> Result<Vec<String>, String> {
    manager.clear_invalid_records().await
}

#[tauri::command]
pub fn get_config() -> Result<AppConfig, String> {
    Ok(AppConfig::load())
}

#[tauri::command]
pub async fn set_config(
    config: AppConfig,
    manager: State<'_, DownloadManager>,
) -> Result<(), String> {
    config.save()?;
    manager.set_max_concurrent(config.max_concurrent).await;
    Ok(())
}

#[tauri::command]
pub async fn get_updater_proxy() -> Result<Option<String>, String> {
    let configured_proxy = AppConfig::load().proxy;
    tauri::async_runtime::spawn_blocking(move || {
        crate::proxy::resolve_updater_proxy(&configured_proxy)
    })
    .await
    .map_err(|error| error.to_string())
}
