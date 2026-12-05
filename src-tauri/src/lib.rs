mod aria2;
pub(crate) use sd_core::atomic_file;
pub mod browser_cookies;
mod browser_session_bridge;
mod commands;
mod config;
mod douyin_cookies;
pub(crate) use sd_core::transfer::direct as direct_file;
mod downloader;
pub mod extension_ipc;
pub(crate) use sd_core::proxy;
mod qbittorrent;
mod sidecar;
mod task_store;
pub(crate) use sd_core::extractor::zhihu;

use downloader::DownloadManager;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(DownloadManager::new())
        .setup(|app| {
            browser_session_bridge::ensure_native_host_registered();
            browser_session_bridge::sync_staged_extension_if_installed(app.handle());
            match extension_ipc::start_server(app.handle().clone()) {
                Ok(ipc_state) => {
                    app.manage(ipc_state);
                }
                Err(error) => {
                    eprintln!("Warning: {error}");
                }
            }
            if crate::config::AppConfig::load().auto_update_ytdlp {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    let manager = handle.state::<DownloadManager>();
                    let _ = manager.update_ytdlp().await;
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::parse_url,
            commands::setup_chrome_session_bridge,
            commands::reveal_browser_extension_dir,
            commands::consume_pending_browser_url,
            commands::cancel_parse,
            commands::update_ytdlp,
            commands::start_download,
            commands::start_batch_download,
            commands::start_image_download,
            commands::start_file_download,
            commands::start_torrent_download,
            commands::retry_download,
            commands::cancel_download,
            commands::pause_file_download,
            commands::resume_file_download,
            commands::cancel_file_download,
            commands::pause_torrent_download,
            commands::resume_torrent_download,
            commands::cancel_torrent_download,
            commands::show_qbittorrent,
            commands::get_tasks,
            commands::get_download_details,
            commands::open_download,
            commands::reveal_download,
            commands::remove_task,
            commands::open_group_folder,
            commands::cancel_group,
            commands::remove_group,
            commands::retry_group_failed,
            commands::clear_history,
            commands::clear_invalid_records,
            commands::get_config,
            commands::set_config,
            commands::get_updater_proxy,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application");

    let shutdown_started = Arc::new(AtomicBool::new(false));
    app.run(move |app_handle, event| {
        if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
            if shutdown_started.swap(true, Ordering::SeqCst) {
                return;
            }

            api.prevent_exit();
            let app_handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                if let Some(ipc_state) = app_handle.try_state::<extension_ipc::ExtensionIpcState>() {
                    ipc_state.shutdown();
                }
                app_handle.state::<DownloadManager>().shutdown().await;
                app_handle.exit(code.unwrap_or(0));
            });
        }
    });
}
