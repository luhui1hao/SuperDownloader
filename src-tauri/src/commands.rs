use crate::config::AppConfig;
use crate::downloader::{
    resolve_organized_download_path, sort_tasks_newest_first, DownloadDetails, DownloadManager,
    GroupFolderTarget, MediaDownloadOptions, MediaType, MultiUrlDownloadResult,
    PlaylistItemPreview, TaskRecord, TaskStatus, TaskType, VideoInfo,
};
use crate::subscriptions::{Subscription, SubscriptionCheckResult};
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
    let resolved_proxy = config.resolve_proxy_for_url(&url);
    let info = manager
        .parse_url(
            &app,
            &request_id,
            &url,
            &resolved_proxy,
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
pub async fn fetch_playlist_items(
    url: String,
    browser: Option<String>,
    browser_cookie_file: Option<String>,
    fallback_title: Option<String>,
    fallback_thumbnail: Option<String>,
    playlist_count: Option<u32>,
    media_type: Option<MediaType>,
    manager: State<'_, DownloadManager>,
) -> Result<Vec<PlaylistItemPreview>, String> {
    let config = AppConfig::load();
    let selected_browser = browser
        .as_deref()
        .or((!config.preferred_browser.is_empty()).then_some(config.preferred_browser.as_str()));
    let resolved_proxy = config.resolve_proxy_for_url(&url);
    manager
        .fetch_playlist_items(
            &url,
            &resolved_proxy,
            selected_browser,
            browser_cookie_file.as_deref(),
            fallback_title.as_deref(),
            fallback_thumbnail.as_deref(),
            playlist_count,
            media_type.unwrap_or(MediaType::Video),
        )
        .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn start_download(
    url: String,
    format_id: String,
    title: Option<String>,
    uploader: Option<String>,
    thumbnail: Option<String>,
    browser: Option<String>,
    browser_cookie_file: Option<String>,
    options: Option<MediaDownloadOptions>,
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
            uploader,
            thumbnail,
            browser,
            browser_cookie_file,
            &format_id,
            false,
            options.unwrap_or_default(),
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
    uploader: Option<String>,
    thumbnail: Option<String>,
    browser: Option<String>,
    browser_cookie_file: Option<String>,
    playlist_count: Option<u32>,
    selected_indices: Option<Vec<u32>>,
    options: Option<MediaDownloadOptions>,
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
            uploader,
            thumbnail,
            browser,
            browser_cookie_file,
            &format_id,
            playlist_count,
            selected_indices,
            options.unwrap_or_default(),
            &config,
        )
        .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn start_image_download(
    url: String,
    title: Option<String>,
    uploader: Option<String>,
    thumbnail: Option<String>,
    browser: Option<String>,
    browser_cookie_file: Option<String>,
    current_index: u32,
    playlist_count: u32,
    all: bool,
    selected_indices: Option<Vec<u32>>,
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
            uploader,
            thumbnail,
            browser,
            browser_cookie_file,
            current_index,
            playlist_count,
            all,
            selected_indices,
            &config,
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
    let download_path =
        resolve_organized_download_path(&config.download_path, &config.organize_mode, &url, None)?;

    manager
        .start_file_download(
            &app,
            &url,
            filename,
            &download_path,
            &config.proxy,
            config.max_concurrent,
            config.file_download_concurrency,
            config.speed_limit_kbps,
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
    let download_path = resolve_organized_download_path(
        &config.download_path,
        &config.organize_mode,
        &magnet,
        None,
    )?;
    manager
        .start_torrent_download(&app, &magnet, &download_path, &config.proxy)
        .await
}

#[tauri::command]
pub async fn start_torrent_file_download(
    torrent_path: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<String, String> {
    let config = AppConfig::load();
    config.validate()?;
    let download_path = resolve_organized_download_path(
        &config.download_path,
        &config.organize_mode,
        "magnet:?xt=urn:btih:0000000000000000000000000000000000000000",
        None,
    )?;
    manager
        .start_torrent_file_download(&app, &torrent_path, &download_path, &config.proxy)
        .await
}

#[tauri::command]
pub async fn start_multi_url_download(
    urls: Vec<String>,
    format_id: Option<String>,
    options: Option<MediaDownloadOptions>,
    mode: Option<String>,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<MultiUrlDownloadResult, String> {
    let config = AppConfig::load();
    config.validate()?;
    std::fs::create_dir_all(&config.download_path)
        .map_err(|error| format!("Failed to create download directory: {error}"))?;
    manager
        .start_multi_url_download(
            &app,
            urls,
            format_id,
            options.unwrap_or_default(),
            mode.as_deref().unwrap_or("media"),
            &config,
        )
        .await
}

#[tauri::command]
pub async fn read_text_file_urls(path: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::downloader::read_text_file_urls(&path))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn pause_all_file_downloads(
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<usize, String> {
    manager.pause_all_file_downloads(&app).await
}

#[tauri::command]
pub async fn resume_all_file_downloads(
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<usize, String> {
    let config = AppConfig::load();
    config.validate()?;
    manager.resume_all_file_downloads(&app, &config).await
}

#[tauri::command]
pub async fn cancel_all_active_media_tasks(
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<usize, String> {
    manager.cancel_all_active_media_tasks(&app).await
}

#[tauri::command]
pub async fn retry_all_failed_tasks(
    scope: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<usize, String> {
    let config = AppConfig::load();
    config.validate()?;
    std::fs::create_dir_all(&config.download_path)
        .map_err(|error| format!("Failed to create download directory: {error}"))?;
    manager.retry_all_failed_tasks(&app, &scope, &config).await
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
                        config.speed_limit_kbps,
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
                config.speed_limit_kbps,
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
            config.speed_limit_kbps,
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
    delete_files: Option<bool>,
    manager: State<'_, DownloadManager>,
) -> Result<(), String> {
    manager
        .remove_task_with_files(&task_id, delete_files.unwrap_or(false))
        .await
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
    delete_files: Option<bool>,
    manager: State<'_, DownloadManager>,
) -> Result<usize, String> {
    manager
        .remove_group(&group_id, delete_files.unwrap_or(false))
        .await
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
pub async fn clear_history(
    delete_files: Option<bool>,
    manager: State<'_, DownloadManager>,
) -> Result<usize, String> {
    manager
        .clear_history(delete_files.unwrap_or(false))
        .await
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
    api_state: State<'_, crate::local_api::LocalApiState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    config.save()?;
    manager.set_max_concurrent(config.max_concurrent).await;
    let _ = api_state.sync_with_config(app, &config);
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

#[tauri::command]
pub async fn get_task_diagnostics(
    task_id: String,
    manager: State<'_, DownloadManager>,
) -> Result<String, String> {
    let config = AppConfig::load();
    manager.get_task_diagnostics(&task_id, &config).await
}

#[tauri::command]
pub async fn list_subscriptions(
    manager: State<'_, DownloadManager>,
) -> Result<Vec<Subscription>, String> {
    Ok(manager.list_subscriptions().await)
}

#[tauri::command]
pub async fn add_subscription(
    url: String,
    check_interval_minutes: u32,
    download_latest_count: u32,
    options: Option<MediaDownloadOptions>,
    is_live_monitor: Option<bool>,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<Subscription, String> {
    let config = AppConfig::load();
    config.validate()?;
    std::fs::create_dir_all(&config.download_path)
        .map_err(|error| format!("Failed to create download directory: {error}"))?;
    manager
        .add_subscription(
            &app,
            &url,
            check_interval_minutes,
            download_latest_count,
            options.unwrap_or_default(),
            is_live_monitor.unwrap_or(false),
            &config,
        )
        .await
}

#[tauri::command]
pub async fn remove_subscription(
    id: String,
    manager: State<'_, DownloadManager>,
) -> Result<(), String> {
    manager.remove_subscription(&id).await
}

#[tauri::command]
pub async fn toggle_subscription(
    id: String,
    enabled: bool,
    manager: State<'_, DownloadManager>,
) -> Result<Subscription, String> {
    manager.toggle_subscription(&id, enabled).await
}

#[tauri::command]
pub async fn check_subscription(
    id: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<SubscriptionCheckResult, String> {
    let config = AppConfig::load();
    config.validate()?;
    manager.check_subscription(&app, &id, &config).await
}

#[tauri::command]
pub async fn check_all_subscriptions(
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<Vec<SubscriptionCheckResult>, String> {
    let config = AppConfig::load();
    config.validate()?;
    Ok(manager.check_all_subscriptions(&app, &config).await)
}

#[tauri::command]
pub async fn get_mobile_cookie_sync_overview() -> Result<crate::mobile_sync::MobileSyncOverview, String> {
    tauri::async_runtime::spawn_blocking(crate::mobile_sync::get_sync_overview)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn start_mobile_cookie_sync(
    platforms: Option<Vec<String>>,
    host: Option<String>,
    state: State<'_, crate::mobile_sync::MobileSyncState>,
    app: tauri::AppHandle,
) -> Result<crate::mobile_sync::MobileSyncSessionInfo, String> {
    state.start(app, platforms, host)
}

#[tauri::command]
pub async fn switch_mobile_cookie_sync_host(
    host: String,
    state: State<'_, crate::mobile_sync::MobileSyncState>,
) -> Result<crate::mobile_sync::MobileSyncSessionInfo, String> {
    state.switch_host(&host)
}

#[tauri::command]
pub async fn stop_mobile_cookie_sync(
    state: State<'_, crate::mobile_sync::MobileSyncState>,
) -> Result<(), String> {
    state.stop();
    Ok(())
}

#[tauri::command]
pub async fn open_mobile_cookie_sync_login(
    platform: String,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let url = crate::mobile_sync::login_url_for_platform(&platform)
        .ok_or_else(|| format!("不支持的平台: {platform}"))?;
    app.opener()
        .open_url(url, None::<String>)
        .map_err(|error| format!("无法打开浏览器登录页: {error}"))
}

#[tauri::command]
pub fn get_builtin_cn_direct_rules() -> Vec<sd_core::proxy::ProxyRule> {
    sd_core::proxy::builtin_cn_direct_preset()
}

#[tauri::command]
pub async fn run_media_tool(
    request: crate::media_tools::MediaToolRequest,
) -> Result<crate::media_tools::MediaToolResult, String> {
    crate::media_tools::run_media_tool(request).await
}

#[tauri::command]
pub async fn download_bilibili_danmaku(
    url: String,
    video_path: String,
) -> Result<String, String> {
    let config = AppConfig::load();
    let proxy = config.resolve_proxy_for_url(&url);
    let ass = crate::danmaku::download_bilibili_danmaku_for_video(
        &url,
        Path::new(&video_path),
        &proxy,
    )
    .await?;
    Ok(ass.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn create_markdown_archive(
    input: crate::markdown_archive::MarkdownArchiveInput,
) -> Result<String, String> {
    let path = crate::markdown_archive::write_markdown_archive(&input)?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn execute_post_queue_action(action: String) -> Result<(), String> {
    crate::media_tools::execute_post_queue_power_action(&action)
}

#[tauri::command]
pub fn start_lan_file_share(
    filepath: String,
    host: Option<String>,
    state: State<'_, crate::lan_bridge::LanBridgeState>,
) -> Result<crate::lan_bridge::LanFileShareInfo, String> {
    state.start_file_share(&filepath, host)
}

#[tauri::command]
pub fn get_lan_file_share_status(
    state: State<'_, crate::lan_bridge::LanBridgeState>,
) -> Option<crate::lan_bridge::LanFileShareInfo> {
    state.get_file_share_status()
}

#[tauri::command]
pub fn stop_lan_file_share(
    state: State<'_, crate::lan_bridge::LanBridgeState>,
) -> Result<(), String> {
    state.stop_file_share();
    Ok(())
}

#[tauri::command]
pub fn start_lan_remote_push(
    host: Option<String>,
    state: State<'_, crate::lan_bridge::LanBridgeState>,
    app: tauri::AppHandle,
) -> Result<crate::lan_bridge::LanRemotePushInfo, String> {
    state.start_remote_push(app, host)
}

#[tauri::command]
pub fn get_lan_remote_push_status(
    state: State<'_, crate::lan_bridge::LanBridgeState>,
) -> Option<crate::lan_bridge::LanRemotePushInfo> {
    state.get_remote_push_status()
}

#[tauri::command]
pub fn stop_lan_remote_push(
    state: State<'_, crate::lan_bridge::LanBridgeState>,
) -> Result<(), String> {
    state.stop_remote_push();
    Ok(())
}

#[tauri::command]
pub fn export_encrypted_backup(path: String, passphrase: String) -> Result<(), String> {
    crate::sync_backup::export_encrypted_backup_to_file(Path::new(&path), &passphrase)
}

#[tauri::command]
pub fn import_encrypted_backup(
    path: String,
    passphrase: String,
) -> Result<crate::sync_backup::BackupRestoreSummary, String> {
    crate::sync_backup::import_encrypted_backup_from_file(Path::new(&path), &passphrase)
}

#[tauri::command]
pub async fn webdav_push_backup(dav: crate::sync_backup::WebDavConfig) -> Result<(), String> {
    crate::sync_backup::webdav_push_backup(&dav).await
}

#[tauri::command]
pub async fn webdav_pull_backup(
    dav: crate::sync_backup::WebDavConfig,
) -> Result<crate::sync_backup::BackupRestoreSummary, String> {
    crate::sync_backup::webdav_pull_backup(&dav).await
}

#[tauri::command]
pub fn get_local_api_status(
    state: State<'_, crate::local_api::LocalApiState>,
) -> crate::local_api::LocalApiStatus {
    state.status()
}
