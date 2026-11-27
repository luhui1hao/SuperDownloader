use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;
use tauri::Manager;
use tauri_plugin_opener::OpenerExt;

const HOST_NAME: &str = "com.luhui.super_downloader.cookie_host";
const EXTENSION_ID: &str = "ddbacnjabnldknjepmocklfbheeogbim";

#[derive(Serialize)]
pub(crate) struct BridgeSetup {
    extension_dir: String,
}

pub(crate) fn setup(app: &tauri::AppHandle) -> Result<BridgeSetup, String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let app_dir = executable
        .parent()
        .ok_or("Application directory is unavailable")?;
    let host_executable = app_dir.join(if cfg!(windows) {
        "super-downloader-cookie-host.exe"
    } else {
        "super-downloader-cookie-host"
    });
    if !host_executable.is_file() {
        return Err("未找到登录同步组件，请重新安装 SuperDownloader".to_string());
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
    .ok_or("未找到登录同步扩展，请重新安装 SuperDownloader")?;
    let chrome =
        chrome_executable().ok_or("未找到 Google Chrome，请安装 Chrome 或导入 cookies.txt")?;
    register_native_host(&host_executable)?;

    app.opener()
        .open_path(extension_dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|error| format!("无法打开扩展文件夹: {error}"))?;
    let mut browser = Command::new(chrome);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        browser.creation_flags(0x0800_0000);
    }
    browser
        .arg("chrome://extensions/")
        .spawn()
        .map_err(|error| format!("无法打开 Chrome 扩展页面: {error}"))?;

    Ok(BridgeSetup {
        extension_dir: extension_dir.to_string_lossy().to_string(),
    })
}

fn host_manifest(executable: &Path) -> serde_json::Value {
    serde_json::json!({
        "name": HOST_NAME,
        "description": "SuperDownloader YouTube, Instagram, X and Reddit session bridge",
        "path": executable,
        "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{EXTENSION_ID}/")],
    })
}

fn register_native_host(executable: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let manifest_path =
        crate::config::AppConfig::config_path().with_file_name("chrome-native-host.json");
    #[cfg(target_os = "macos")]
    let manifest_path = dirs::home_dir()
        .ok_or("用户目录不可用")?
        .join("Library/Application Support/Google/Chrome/NativeMessagingHosts")
        .join(format!("{HOST_NAME}.json"));
    #[cfg(not(any(windows, target_os = "macos")))]
    let manifest_path = dirs::config_dir()
        .ok_or("用户配置目录不可用")?
        .join("google-chrome/NativeMessagingHosts")
        .join(format!("{HOST_NAME}.json"));

    let content =
        serde_json::to_vec_pretty(&host_manifest(executable)).map_err(|error| error.to_string())?;
    crate::atomic_file::write(&manifest_path, &content)
        .map_err(|error| format!("无法注册登录同步组件: {error}"))?;

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let output = Command::new("reg.exe")
            .creation_flags(0x0800_0000)
            .args([
                "add",
                &format!(r"HKCU\Software\Google\Chrome\NativeMessagingHosts\{HOST_NAME}"),
                "/ve",
                "/t",
                "REG_SZ",
                "/d",
            ])
            .arg(&manifest_path)
            .arg("/f")
            .output()
            .map_err(|error| format!("无法注册 Chrome 登录同步组件: {error}"))?;
        if !output.status.success() {
            return Err("无法注册 Chrome 登录同步组件，请检查当前用户的注册表权限".to_string());
        }
    }
    Ok(())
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
}
