use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;
use tauri::Manager;
use tauri_plugin_opener::OpenerExt;

const HOST_NAME: &str = "com.luhui.super_downloader.cookie_host";
const EXTENSION_ID: &str = "ddbacnjabnldknjepmocklfbheeogbim";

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

pub(crate) fn setup(app: &tauri::AppHandle, browser: Option<&str>) -> Result<BridgeSetup, String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let app_dir = executable
        .parent()
        .ok_or("Application directory is unavailable")?;
    let host_executable = host_executable_in_dir(app_dir);
    if !host_executable.is_file() {
        return Err("未找到浏览器扩展桥接组件，请重新安装 SuperDownloader".to_string());
    }

    let resource_dir = app
        .path()
        .resource_dir()
        .map_err(|error| error.to_string())?;
    let extension_dir = [
        resource_dir.join("browser-extension"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../browser-extension"),
    ]
    .into_iter()
    .find(|path| path.join("manifest.json").is_file())
    .ok_or("未找到浏览器扩展目录，请重新安装 SuperDownloader")?;

    let (target_browser, browser_path) = resolve_browser_executable(browser)?;
    register_native_host(&host_executable)?;

    app.opener()
        .open_path(extension_dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|error| format!("无法打开扩展文件夹: {error}"))?;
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

    Ok(BridgeSetup {
        extension_dir: extension_dir.to_string_lossy().to_string(),
        browser: target_browser.as_str().to_string(),
    })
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
}
