use crate::config::AppConfig;
use crate::downloader::{DownloadManager, DownloadTask, VideoInfo};
use tauri::State;

#[tauri::command]
pub async fn parse_url(
    url: String,
    manager: State<'_, DownloadManager>,
    app: tauri::AppHandle,
) -> Result<VideoInfo, String> {
    let config = AppConfig::load();
    manager.parse_url(&app, &url, &config.proxy).await
}

#[tauri::command]
pub async fn start_download(
    url: String,
    format_id: String,
    title: Option<String>,
    thumbnail: Option<String>,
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
            &format_id,
            false,
            &config.download_path,
            &config.filename_template,
            &config.proxy,
            config.max_concurrent,
        )
        .await
}

#[tauri::command]
pub async fn start_batch_download(
    url: String,
    format_id: String,
    title: Option<String>,
    thumbnail: Option<String>,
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
            &format_id,
            true,
            &config.download_path,
            &config.filename_template,
            &config.proxy,
            config.max_concurrent,
        )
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

    let new_task_id = manager
        .start_download(
            &app,
            &original_task.url,
            Some(original_task.title),
            original_task.thumbnail,
            &original_task.format_id,
            original_task.is_playlist,
            &config.download_path,
            &config.filename_template,
            &config.proxy,
            config.max_concurrent,
        )
        .await?;

    manager.tasks.lock().await.remove(&task_id);
    Ok(new_task_id)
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
pub async fn get_tasks(manager: State<'_, DownloadManager>) -> Result<Vec<DownloadTask>, String> {
    let tasks = manager.tasks.lock().await;
    Ok(tasks.values().cloned().collect())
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
