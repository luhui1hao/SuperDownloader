mod aria2;
pub(crate) use sd_core::atomic_file;
pub mod browser_cookies;
mod browser_session_bridge;
mod commands;
mod config;
pub mod danmaku;
mod douyin_cookies;
pub(crate) use sd_core::transfer::direct as direct_file;
mod downloader;
pub mod extension_ipc;
pub mod lan_bridge;
pub mod local_api;
pub mod markdown_archive;
pub mod media_tools;
pub mod mobile_sync;
mod notifications;
pub(crate) use sd_core::proxy;
mod qbittorrent;
mod sidecar;
mod subscriptions;
pub mod sync_backup;
mod task_store;
mod tray;
pub(crate) use sd_core::extractor::zhihu;

use downloader::DownloadManager;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let force_quit = Arc::new(AtomicBool::new(false));
    let tray_force_quit = force_quit.clone();
    let close_force_quit = force_quit.clone();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(DownloadManager::new())
        .manage(mobile_sync::MobileSyncState::new())
        .manage(lan_bridge::LanBridgeState::new())
        .manage(local_api::LocalApiState::new())
        .setup(move |app| {
            if let Err(error) = tray::setup_tray(app.handle(), tray_force_quit) {
                eprintln!("Warning: {error}");
            }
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
            let boot_config = crate::config::AppConfig::load();
            if boot_config.local_api_enabled {
                if let Err(err) = app
                    .state::<local_api::LocalApiState>()
                    .sync_with_config(app.handle().clone(), &boot_config)
                {
                    eprintln!("Warning: {err}");
                }
            }
            if boot_config.auto_update_ytdlp {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    let manager = handle.state::<DownloadManager>();
                    let _ = manager.update_ytdlp().await;
                });
            }
            let sub_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut ticker = tokio::time::interval(std::time::Duration::from_secs(60));
                ticker.tick().await;
                loop {
                    ticker.tick().await;
                    let manager = sub_handle.state::<DownloadManager>();
                    manager.check_due_subscriptions(&sub_handle).await;
                }
            });
            Ok(())
        })
        .on_window_event(move |window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main"
                    && !close_force_quit.load(Ordering::SeqCst)
                    && crate::config::AppConfig::load().close_to_tray
                {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::parse_url,
            commands::fetch_playlist_items,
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
            commands::start_torrent_file_download,
            commands::start_multi_url_download,
            commands::read_text_file_urls,
            commands::pause_all_file_downloads,
            commands::resume_all_file_downloads,
            commands::cancel_all_active_media_tasks,
            commands::retry_all_failed_tasks,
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
            commands::get_task_diagnostics,
            commands::list_subscriptions,
            commands::add_subscription,
            commands::remove_subscription,
            commands::toggle_subscription,
            commands::check_subscription,
            commands::check_all_subscriptions,
            commands::get_mobile_cookie_sync_overview,
            commands::start_mobile_cookie_sync,
            commands::switch_mobile_cookie_sync_host,
            commands::stop_mobile_cookie_sync,
            commands::open_mobile_cookie_sync_login,
            commands::get_builtin_cn_direct_rules,
            commands::run_media_tool,
            commands::download_bilibili_danmaku,
            commands::create_markdown_archive,
            commands::execute_post_queue_action,
            commands::start_lan_file_share,
            commands::get_lan_file_share_status,
            commands::stop_lan_file_share,
            commands::start_lan_remote_push,
            commands::get_lan_remote_push_status,
            commands::stop_lan_remote_push,
            commands::export_encrypted_backup,
            commands::import_encrypted_backup,
            commands::webdav_push_backup,
            commands::webdav_pull_backup,
            commands::get_local_api_status,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application");

    let shutdown_started = Arc::new(AtomicBool::new(false));
    app.run(move |app_handle, event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen {
            has_visible_windows,
            ..
        } = event
        {
            if !has_visible_windows {
                tray::show_main_window(app_handle);
            }
            return;
        }
        if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
            if shutdown_started.swap(true, Ordering::SeqCst) {
                return;
            }
            force_quit.store(true, Ordering::SeqCst);

            api.prevent_exit();
            let app_handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                if let Some(ipc_state) = app_handle.try_state::<extension_ipc::ExtensionIpcState>() {
                    ipc_state.shutdown();
                }
                if let Some(sync_state) = app_handle.try_state::<mobile_sync::MobileSyncState>() {
                    sync_state.stop();
                }
                if let Some(lan_state) = app_handle.try_state::<lan_bridge::LanBridgeState>() {
                    lan_state.stop_all();
                }
                if let Some(api_state) = app_handle.try_state::<local_api::LocalApiState>() {
                    api_state.stop();
                }
                app_handle.state::<DownloadManager>().shutdown().await;
                app_handle.exit(code.unwrap_or(0));
            });
        }
    });
}
