use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

const TRAY_ID: &str = "main-tray";
const MENU_STATUS_ID: &str = "tray-status";
const MENU_SHOW_ID: &str = "tray-show";
const MENU_QUIT_ID: &str = "tray-quit";

pub struct TrayState {
    status_item: MenuItem<Wry>,
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn setup_tray(app: &AppHandle, force_quit: Arc<AtomicBool>) -> Result<(), String> {
    let status_item = MenuItem::with_id(app, MENU_STATUS_ID, "空闲中", false, None::<&str>)
        .map_err(|error| format!("Failed to create tray status item: {error}"))?;
    let separator = PredefinedMenuItem::separator(app)
        .map_err(|error| format!("Failed to create tray separator: {error}"))?;
    let show_item = MenuItem::with_id(app, MENU_SHOW_ID, "显示主窗口", true, None::<&str>)
        .map_err(|error| format!("Failed to create tray show item: {error}"))?;
    let quit_item = MenuItem::with_id(
        app,
        MENU_QUIT_ID,
        "退出 SuperDownloader",
        true,
        None::<&str>,
    )
    .map_err(|error| format!("Failed to create tray quit item: {error}"))?;

    let menu = Menu::with_items(app, &[&status_item, &separator, &show_item, &quit_item])
        .map_err(|error| format!("Failed to build tray menu: {error}"))?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("SuperDownloader · 空闲中")
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(move |app_handle, event| match event.id().as_ref() {
            MENU_SHOW_ID => show_main_window(app_handle),
            MENU_QUIT_ID => {
                force_quit.store(true, Ordering::SeqCst);
                app_handle.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if !cfg!(target_os = "macos") {
                    show_main_window(tray.app_handle());
                }
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder
        .build(app)
        .map_err(|error| format!("Failed to initialize system tray: {error}"))?;

    app.manage(TrayState { status_item });
    Ok(())
}

pub fn update_tray_status(app: &AppHandle, active_count: usize) {
    let text = if active_count == 0 {
        "空闲中".to_string()
    } else {
        format!("正在下载 {active_count} 个任务")
    };
    if let Some(state) = app.try_state::<TrayState>() {
        let _ = state.status_item.set_text(&text);
    }
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(format!("SuperDownloader · {text}")));
    }
}
