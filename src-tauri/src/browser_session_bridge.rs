use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;
use tauri::Manager;
use tauri_plugin_opener::OpenerExt;

const HOST_NAME: &str = "com.luhui.super_downloader.cookie_host";
const EXTENSION_ID: &str = "ddbacnjabnldknjepmocklfbheeogbim";
const FIREFOX_EXTENSION_ID: &str = "superdownloader@luhui.dev";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BridgeBrowser {
    Chrome,
    Edge,
}

impl BridgeBrowser {
    fn from_name(name: Option<&str>) -> Option<Self> {
        match name.map(str::trim).filter(|value| !value.is_empty()) {
            Some("chrome") => Some(Self::Chrome),
            Some("edge") => Some(Self::Edge),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Chrome => "chrome",
            Self::Edge => "edge",
        }
    }

    fn display_name(self) -> &'static str {
        match self {
            Self::Chrome => "Google Chrome",
            Self::Edge => "Microsoft Edge",
        }
    }

    fn extensions_url(self) -> &'static str {
        match self {
            Self::Chrome => "chrome://extensions/",
            Self::Edge => "edge://extensions/",
        }
    }
}

#[derive(Serialize)]
pub(crate) struct BridgeSetup {
    extension_dir: String,
    browser: String,
}

pub(crate) fn ensure_native_host_registered() {
    let Ok(executable) = std::env::current_exe() else {
        return;
    };
    let Some(app_dir) = executable.parent() else {
        return;
    };
    let host_executable = host_executable_in_dir(app_dir);
    if host_executable.is_file() {
        let _ = register_native_host(&host_executable);
    }
}

pub(crate) fn sync_staged_extension_if_installed(app: &tauri::AppHandle) {
    let target_dir = staged_extension_dir();
    if !target_dir.join("manifest.json").is_file() {
        return;
    }
    if let Ok(source_dir) = resolve_source_extension_dir(app) {
        let _ = sync_extension_dir(&source_dir, &target_dir);
    }
}

pub(crate) fn reveal_extension_folder(app: &tauri::AppHandle) -> Result<String, String> {
    let source_dir = resolve_source_extension_dir(app)?;
    let extension_dir = staged_extension_dir();
    sync_extension_dir(&source_dir, &extension_dir)?;
    reveal_directory(app, &extension_dir)?;
    Ok(extension_dir.to_string_lossy().to_string())
}

pub(crate) fn setup(app: &tauri::AppHandle, browser: Option<&str>) -> Result<BridgeSetup, String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let app_dir = executable
        .parent()
        .ok_or("Application directory is unavailable")?;
    let host_executable = host_executable_in_dir(app_dir);
    if !host_executable.is_file() {
        return Err("未找到浏览器扩展桥接组件，请重新安装 SuperDownloader".to_string());
    }

    let source_extension_dir = resolve_source_extension_dir(app)?;
    let extension_dir = staged_extension_dir();
    sync_extension_dir(&source_extension_dir, &extension_dir)?;

    let (target_browser, browser_path) = resolve_browser_executable(browser)?;
    register_native_host(&host_executable)?;

    let mut process = Command::new(browser_path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        process.creation_flags(0x0800_0000);
    }
    process
        .arg(target_browser.extensions_url())
        .spawn()
        .map_err(|error| {
            format!(
                "无法打开 {} 扩展页面: {error}",
                target_browser.display_name()
            )
        })?;
    reveal_directory(app, &extension_dir)?;

    Ok(BridgeSetup {
        extension_dir: extension_dir.to_string_lossy().to_string(),
        browser: target_browser.as_str().to_string(),
    })
}

fn staged_extension_dir() -> PathBuf {
    crate::config::AppConfig::config_path().with_file_name("browser-extension")
}

fn resolve_source_extension_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let mut candidates = Vec::new();
    if let Ok(resource_dir) = app.path().resource_dir() {
        candidates.push(resource_dir.join("browser-extension"));
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../browser-extension"));
    candidates
        .into_iter()
        .find(|path| path.join("manifest.json").is_file())
        .ok_or_else(|| "未找到浏览器扩展目录，请重新安装 SuperDownloader".to_string())
}

fn reveal_directory(app: &tauri::AppHandle, extension_dir: &Path) -> Result<(), String> {
    if app.opener().reveal_item_in_dir(extension_dir).is_ok() {
        return Ok(());
    }
    app.opener()
        .open_path(extension_dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|error| format!("无法打开扩展文件夹: {error}"))
}

fn should_include_extension_entry(file_name: &str) -> bool {
    if file_name.starts_with('.') {
        return false;
    }
    if file_name.eq_ignore_ascii_case("README.md") {
        return false;
    }
    if file_name.ends_with(".test.mjs")
        || file_name.ends_with(".test.js")
        || file_name.ends_with(".test.ts")
    {
        return false;
    }
    true
}

fn sync_extension_dir(source: &Path, target: &Path) -> Result<(), String> {
    if !source.join("manifest.json").is_file() {
        return Err("未找到浏览器扩展清单文件，请重新安装 SuperDownloader".to_string());
    }
    if let (Ok(src_canon), Ok(dst_canon)) = (fs::canonicalize(source), fs::canonicalize(target)) {
        if src_canon == dst_canon {
            return Ok(());
        }
    }
    sync_dir_recursive(source, target).map_err(|error| format!("无法准备浏览器扩展目录: {error}"))?;
    if !target.join("manifest.json").is_file() {
        return Err("浏览器扩展目录同步不完整，请重试".to_string());
    }
    Ok(())
}

fn sync_dir_recursive(source: &Path, target: &Path) -> std::io::Result<()> {
    fs::create_dir_all(target)?;
    let mut expected_names = HashSet::<OsString>::new();

    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let file_name = entry.file_name();
        let Some(name_str) = file_name.to_str() else {
            continue;
        };
        if !should_include_extension_entry(name_str) {
            continue;
        }
        let source_path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        let target_path = target.join(&file_name);
        expected_names.insert(file_name);

        if file_type.is_dir() {
            if target_path.is_file() {
                fs::remove_file(&target_path)?;
            }
            sync_dir_recursive(&source_path, &target_path)?;
        } else if file_type.is_file() {
            if target_path.is_dir() {
                fs::remove_dir_all(&target_path)?;
            }
            let bytes = fs::read(&source_path)?;
            let unchanged = fs::read(&target_path)
                .map(|existing| existing == bytes)
                .unwrap_or(false);
            if !unchanged {
                crate::atomic_file::write(&target_path, &bytes)?;
            }
        }
    }

    for entry in fs::read_dir(target)? {
        let entry = entry?;
        if !expected_names.contains(&entry.file_name()) {
            let stale_path = entry.path();
            if stale_path.is_dir() {
                fs::remove_dir_all(stale_path)?;
            } else {
                fs::remove_file(stale_path)?;
            }
        }
    }
    Ok(())
}

fn host_executable_in_dir(app_dir: &Path) -> PathBuf {
    app_dir.join(if cfg!(windows) {
        "super-downloader-cookie-host.exe"
    } else {
        "super-downloader-cookie-host"
    })
}

fn host_manifest(executable: &Path) -> serde_json::Value {
    serde_json::json!({
        "name": HOST_NAME,
        "description": "SuperDownloader browser extension bridge for download handoff and session sync",
        "path": executable,
        "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{EXTENSION_ID}/")],
    })
}

fn firefox_host_manifest(executable: &Path) -> serde_json::Value {
    serde_json::json!({
        "name": HOST_NAME,
        "description": "SuperDownloader browser extension bridge for Firefox",
        "path": executable,
        "type": "stdio",
        "allowed_extensions": [FIREFOX_EXTENSION_ID],
    })
}

fn firefox_native_host_manifest_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        Some(crate::config::AppConfig::config_path().with_file_name("firefox-native-host.json"))
    }
    #[cfg(target_os = "macos")]
    {
        let home = dirs::home_dir()?;
        Some(
            home.join("Library/Application Support/Mozilla/NativeMessagingHosts")
                .join(format!("{HOST_NAME}.json")),
        )
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let home = dirs::home_dir()?;
        Some(
            home.join(".mozilla/native-messaging-hosts")
                .join(format!("{HOST_NAME}.json")),
        )
    }
}

fn native_host_manifest_paths() -> Result<Vec<PathBuf>, String> {
    #[cfg(windows)]
    {
        Ok(vec![
            crate::config::AppConfig::config_path().with_file_name("chrome-native-host.json"),
        ])
    }
    #[cfg(target_os = "macos")]
    {
        let home = dirs::home_dir().ok_or("用户目录不可用")?;
        Ok(vec![
            home.join("Library/Application Support/Google/Chrome/NativeMessagingHosts")
                .join(format!("{HOST_NAME}.json")),
            home.join("Library/Application Support/Microsoft Edge/NativeMessagingHosts")
                .join(format!("{HOST_NAME}.json")),
        ])
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let config_dir = dirs::config_dir().ok_or("用户配置目录不可用")?;
        Ok(vec![
            config_dir
                .join("google-chrome/NativeMessagingHosts")
                .join(format!("{HOST_NAME}.json")),
            config_dir
                .join("microsoft-edge/NativeMessagingHosts")
                .join(format!("{HOST_NAME}.json")),
        ])
    }
}

fn register_native_host(executable: &Path) -> Result<(), String> {
    let manifest_paths = native_host_manifest_paths()?;
    let content =
        serde_json::to_vec_pretty(&host_manifest(executable)).map_err(|error| error.to_string())?;
    for manifest_path in &manifest_paths {
        crate::atomic_file::write(manifest_path, &content)
            .map_err(|error| format!("无法注册浏览器桥接组件: {error}"))?;
    }

    if let Some(ff_path) = firefox_native_host_manifest_path() {
        if let Ok(ff_content) = serde_json::to_vec_pretty(&firefox_host_manifest(executable)) {
            let _ = crate::atomic_file::write(&ff_path, &ff_content);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let ff_key = format!(r"HKCU\Software\Mozilla\NativeMessagingHosts\{HOST_NAME}");
                let _ = Command::new("reg.exe")
                    .creation_flags(0x0800_0000)
                    .args(["add", &ff_key, "/ve", "/t", "REG_SZ", "/d"])
                    .arg(&ff_path)
                    .arg("/f")
                    .output();
            }
        }
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let manifest_path = &manifest_paths[0];
        let registry_keys = [
            format!(r"HKCU\Software\Google\Chrome\NativeMessagingHosts\{HOST_NAME}"),
            format!(r"HKCU\Software\Microsoft\Edge\NativeMessagingHosts\{HOST_NAME}"),
        ];
        for key in registry_keys {
            let output = Command::new("reg.exe")
                .creation_flags(0x0800_0000)
                .args(["add", &key, "/ve", "/t", "REG_SZ", "/d"])
                .arg(manifest_path)
                .arg("/f")
                .output()
                .map_err(|error| format!("无法注册浏览器桥接组件: {error}"))?;
            if !output.status.success() {
                return Err("无法注册浏览器桥接组件，请检查当前用户的注册表权限".to_string());
            }
        }
    }
    Ok(())
}

fn resolve_browser_executable(requested: Option<&str>) -> Result<(BridgeBrowser, PathBuf), String> {
    if let Some(browser) = BridgeBrowser::from_name(requested) {
        return browser_executable(browser)
            .map(|path| (browser, path))
            .ok_or_else(|| format!("未找到 {}，请确认已安装该浏览器", browser.display_name()));
    }

    for browser in [BridgeBrowser::Chrome, BridgeBrowser::Edge] {
        if let Some(path) = browser_executable(browser) {
            return Ok((browser, path));
        }
    }
    Err("未找到 Google Chrome 或 Microsoft Edge，请先安装浏览器".to_string())
}

fn browser_executable(browser: BridgeBrowser) -> Option<PathBuf> {
    match browser {
        BridgeBrowser::Chrome => chrome_executable(),
        BridgeBrowser::Edge => edge_executable(),
    }
}

fn chrome_executable() -> Option<PathBuf> {
    #[cfg(windows)]
    let candidates: Vec<_> = ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|root| PathBuf::from(root).join("Google/Chrome/Application/chrome.exe"))
        .collect();
    #[cfg(target_os = "macos")]
    let candidates = vec![
        PathBuf::from("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"),
        dirs::home_dir()?.join("Applications/Google Chrome.app/Contents/MacOS/Google Chrome"),
    ];
    #[cfg(not(any(windows, target_os = "macos")))]
    let candidates = vec![
        PathBuf::from("/usr/bin/google-chrome"),
        PathBuf::from("/opt/google/chrome/chrome"),
    ];
    candidates.into_iter().find(|path| path.is_file())
}

fn edge_executable() -> Option<PathBuf> {
    #[cfg(windows)]
    let candidates: Vec<_> = ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|root| PathBuf::from(root).join("Microsoft/Edge/Application/msedge.exe"))
        .collect();
    #[cfg(target_os = "macos")]
    let candidates = vec![
        PathBuf::from("/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"),
        dirs::home_dir()?.join("Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"),
    ];
    #[cfg(not(any(windows, target_os = "macos")))]
    let candidates = vec![
        PathBuf::from("/usr/bin/microsoft-edge"),
        PathBuf::from("/opt/microsoft/msedge/msedge"),
    ];
    candidates.into_iter().find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_manifest_uses_a_fixed_origin_and_the_installed_host() {
        let path = Path::new("/app/super-downloader-cookie-host");
        let manifest = host_manifest(path);
        assert_eq!(manifest["name"], HOST_NAME);
        assert_eq!(manifest["path"], path.to_string_lossy().as_ref());
        assert_eq!(
            manifest["allowed_origins"],
            serde_json::json!([format!("chrome-extension://{EXTENSION_ID}/")])
        );
        assert_eq!(manifest["type"], "stdio");
    }

    #[test]
    fn parses_supported_bridge_browser_names() {
        assert_eq!(
            BridgeBrowser::from_name(Some("chrome")),
            Some(BridgeBrowser::Chrome)
        );
        assert_eq!(
            BridgeBrowser::from_name(Some("edge")),
            Some(BridgeBrowser::Edge)
        );
        assert_eq!(BridgeBrowser::from_name(Some("firefox")), None);
        assert_eq!(BridgeBrowser::from_name(None), None);
        assert_eq!(BridgeBrowser::Edge.extensions_url(), "edge://extensions/");
    }

    #[test]
    fn sync_extension_dir_copies_runtime_files_and_prunes_stale_entries() {
        let root = std::env::temp_dir().join(format!(
            "super-downloader-ext-sync-{}",
            uuid::Uuid::new_v4()
        ));
        let source = root.join("source");
        let target = root.join("target");
        fs::create_dir_all(source.join("icons")).unwrap();
        fs::create_dir_all(target.join("old-dir")).unwrap();

        fs::write(source.join("manifest.json"), br#"{"manifest_version":3}"#).unwrap();
        fs::write(source.join("background.js"), b"console.log('v2');").unwrap();
        fs::write(source.join("icons/icon16.png"), b"png-bytes").unwrap();
        fs::write(source.join("background.test.mjs"), b"test").unwrap();
        fs::write(source.join("README.md"), b"docs").unwrap();
        fs::write(source.join(".DS_Store"), b"junk").unwrap();

        fs::write(target.join("background.js"), b"console.log('v1');").unwrap();
        fs::write(target.join("stale.js"), b"old").unwrap();
        fs::write(target.join("old-dir/file.txt"), b"old").unwrap();

        sync_extension_dir(&source, &target).unwrap();

        assert_eq!(
            fs::read(target.join("manifest.json")).unwrap(),
            br#"{"manifest_version":3}"#
        );
        assert_eq!(
            fs::read(target.join("background.js")).unwrap(),
            b"console.log('v2');"
        );
        assert_eq!(fs::read(target.join("icons/icon16.png")).unwrap(), b"png-bytes");
        assert!(!target.join("background.test.mjs").exists());
        assert!(!target.join("README.md").exists());
        assert!(!target.join(".DS_Store").exists());
        assert!(!target.join("stale.js").exists());
        assert!(!target.join("old-dir").exists());

        fs::remove_dir_all(root).unwrap();
    }
}
