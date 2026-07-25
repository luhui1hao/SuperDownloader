mod commands;
mod config;
mod downloader;

use downloader::DownloadManager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(DownloadManager::new())
        .invoke_handler(tauri::generate_handler![
            commands::parse_url,
            commands::start_download,
            commands::start_batch_download,
            commands::retry_download,
            commands::cancel_download,
            commands::get_tasks,
            commands::open_download,
            commands::reveal_download,
            commands::remove_task,
            commands::get_config,
            commands::set_config,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
