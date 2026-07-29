use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use tokio::time::{sleep, timeout};

const COOKIE_MAX_AGE: Duration = Duration::from_secs(30 * 60);
const CHROME_START_TIMEOUT: Duration = Duration::from_secs(10);
const COOKIE_EXPORT_TIMEOUT: Duration = Duration::from_secs(30);
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const COOKIE_EXPORT_SCRIPT: &str = r#"
const port = Deno.env.get('SUPER_DOWNLOADER_CDP_PORT');
const mediaUrl = Deno.env.get('SUPER_DOWNLOADER_MEDIA_URL');
const outputPath = Deno.env.get('SUPER_DOWNLOADER_COOKIE_PATH');

if (!port || !mediaUrl || !outputPath) {
  throw new Error('Missing cookie export configuration');
}

const endpoint = `http://127.0.0.1:${port}`;
const targetResponse = await fetch(`${endpoint}/json/new?${encodeURIComponent(mediaUrl)}`, {
  method: 'PUT',
});
if (!targetResponse.ok) {
  throw new Error(`Unable to open Douyin page (${targetResponse.status})`);
}

const versionResponse = await fetch(`${endpoint}/json/version`);
if (!versionResponse.ok) {
  throw new Error(`Unable to connect to browser (${versionResponse.status})`);
}
const version = await versionResponse.json();
const socket = new WebSocket(version.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
  const timer = setTimeout(() => reject(new Error('Browser connection timed out')), 5000);
  socket.addEventListener('open', () => {
    clearTimeout(timer);
    resolve();
  }, { once: true });
  socket.addEventListener('error', () => {
    clearTimeout(timer);
    reject(new Error('Browser connection failed'));
  }, { once: true });
});

let commandId = 0;
async function getCookies() {
  const id = ++commandId;
  const response = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('Cookie request timed out')), 5000);
    const onMessage = (event) => {
      const message = JSON.parse(event.data);
      if (message.id !== id) return;
      clearTimeout(timer);
      socket.removeEventListener('message', onMessage);
      if (message.error) reject(new Error(message.error.message));
      else resolve(message.result.cookies);
    };
    socket.addEventListener('message', onMessage);
  });
  socket.send(JSON.stringify({ id, method: 'Storage.getCookies' }));
  return await response;
}

let cookies = [];
for (let attempt = 0; attempt < 28; attempt += 1) {
  cookies = (await getCookies()).filter((cookie) =>
    cookie.name && /(^|\.)(douyin\.com|iesdouyin\.com)$/i.test(cookie.domain)
  );
  const names = new Set(cookies.filter((cookie) => cookie.value).map((cookie) => cookie.name));
  const sessionReady = ['s_v_web_id', 'ttwid', 'odin_tt', '__ac_signature']
    .every((name) => names.has(name));
  if (sessionReady && cookies.length >= 30) break;
  await new Promise((resolve) => setTimeout(resolve, 750));
}
socket.close();

const finalNames = new Set(cookies.filter((cookie) => cookie.value).map((cookie) => cookie.name));
if (
  cookies.length < 30 ||
  !['s_v_web_id', 'ttwid', 'odin_tt', '__ac_signature'].every((name) => finalNames.has(name))
) {
  throw new Error('Douyin did not provide a fresh anonymous session');
}

const clean = (value) => String(value).replaceAll('\t', '').replaceAll('\r', '').replaceAll('\n', '');
const lines = ['# Netscape HTTP Cookie File', ''];
for (const cookie of cookies) {
  const domain = `${cookie.httpOnly ? '#HttpOnly_' : ''}${clean(cookie.domain)}`;
  lines.push([
    domain,
    cookie.domain.startsWith('.') ? 'TRUE' : 'FALSE',
    clean(cookie.path),
    cookie.secure ? 'TRUE' : 'FALSE',
    cookie.expires > 0 ? Math.floor(cookie.expires) : 0,
    clean(cookie.name),
    clean(cookie.value),
  ].join('\t'));
}
await Deno.writeTextFile(outputPath, `${lines.join('\n')}\n`, { createNew: true });
"#;

fn hidden_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command.kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

pub(crate) fn is_douyin_url(value: &str) -> bool {
    url::Url::parse(value)
        .ok()
        .and_then(|url| url.host_str().map(str::to_ascii_lowercase))
        .is_some_and(|host| host == "douyin.com" || host.ends_with(".douyin.com"))
}

fn cookie_file_path() -> PathBuf {
    crate::config::AppConfig::config_path()
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("cache")
        .join("douyin-cookies.txt")
}

fn cookie_file_is_valid(path: &Path) -> bool {
    fs::read_to_string(path).is_ok_and(|content| cookie_text_is_valid(&content))
}

fn cookie_text_is_valid(content: &str) -> bool {
    content.lines().any(|line| {
        let fields = line.split('\t').collect::<Vec<_>>();
        fields.len() == 7 && fields[5] == "s_v_web_id" && !fields[6].is_empty()
    })
}

fn cookie_file_is_fresh(path: &Path) -> bool {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .is_some_and(|age| age <= COOKIE_MAX_AGE)
}

pub(crate) fn existing_cookie_file(url: &str) -> Option<PathBuf> {
    if !is_douyin_url(url) {
        return None;
    }
    let path = cookie_file_path();
    cookie_file_is_valid(&path).then_some(path)
}

pub(crate) async fn ensure_cookie_file(
    url: &str,
    proxy: &str,
    deno_path: Option<&Path>,
    gate: &Arc<Mutex<()>>,
    force_refresh: bool,
) -> Result<PathBuf, String> {
    if !is_douyin_url(url) {
        return Err("Cookie refresh is only available for Douyin URLs".to_string());
    }

    let _gate = gate.lock().await;
    let cookie_path = cookie_file_path();
    if !force_refresh && cookie_file_is_valid(&cookie_path) && cookie_file_is_fresh(&cookie_path) {
        return Ok(cookie_path);
    }

    let refresh_result = refresh_cookie_file(url, proxy, deno_path, &cookie_path).await;
    match refresh_result {
        Ok(()) => Ok(cookie_path),
        Err(_) if !force_refresh && cookie_file_is_valid(&cookie_path) => Ok(cookie_path),
        Err(error) => Err(error),
    }
}

async fn refresh_cookie_file(
    url: &str,
    proxy: &str,
    deno_path: Option<&Path>,
    cookie_path: &Path,
) -> Result<(), String> {
    let deno_path = deno_path.ok_or_else(|| {
        "The bundled JavaScript runtime is unavailable for Douyin cookie refresh".to_string()
    })?;
    let browser_path = find_browser().ok_or_else(|| {
        "Chrome or Edge is required to create an anonymous Douyin session".to_string()
    })?;

    if let Some(parent) = cookie_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Failed to create Douyin cookie directory: {error}"))?;
    }

    let profile_path =
        std::env::temp_dir().join(format!("super-downloader-douyin-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&profile_path)
        .map_err(|error| format!("Failed to create temporary browser profile: {error}"))?;
    let staged_cookie_path =
        cookie_path.with_file_name(format!(".douyin-cookies.{}.tmp", uuid::Uuid::new_v4()));

    let mut chrome = hidden_command(&browser_path);
    chrome
        .arg(format!(
            "--user-data-dir={}",
            profile_path.to_string_lossy()
        ))
        .args([
            "--profile-directory=Default",
            "--remote-debugging-port=0",
            "--headless=new",
            "--disable-gpu",
            "--no-first-run",
            "--no-default-browser-check",
            "--mute-audio",
            "--window-size=1280,900",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if !proxy.trim().is_empty() {
        chrome.arg(format!("--proxy-server={}", proxy.trim()));
    }
    chrome.arg("about:blank");

    let mut child = chrome
        .spawn()
        .map_err(|error| format!("Failed to start browser for Douyin: {error}"))?;
    let pid = child.id();

    let result = async {
        let port = wait_for_devtools_port(&profile_path, &mut child).await?;
        let output = timeout(
            COOKIE_EXPORT_TIMEOUT,
            hidden_command(deno_path)
                .args(["eval", "--quiet", "--no-config", COOKIE_EXPORT_SCRIPT])
                .env("SUPER_DOWNLOADER_CDP_PORT", port.to_string())
                .env("SUPER_DOWNLOADER_MEDIA_URL", url)
                .env("SUPER_DOWNLOADER_COOKIE_PATH", &staged_cookie_path)
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .output(),
        )
        .await
        .map_err(|_| "Timed out while creating a Douyin anonymous session".to_string())?
        .map_err(|error| format!("Failed to run Douyin cookie exporter: {error}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(if stderr.trim().is_empty() {
                "Unable to create a Douyin anonymous session".to_string()
            } else {
                format!(
                    "Unable to create a Douyin anonymous session: {}",
                    stderr.trim()
                )
            });
        }
        if !cookie_file_is_valid(&staged_cookie_path) {
            return Err("Browser returned an invalid Douyin cookie file".to_string());
        }

        crate::atomic_file::replace(&staged_cookie_path, cookie_path)
            .map_err(|error| format!("Failed to activate Douyin cookies: {error}"))
    }
    .await;

    stop_browser(&mut child, pid).await;
    let _ = fs::remove_file(&staged_cookie_path);
    let _ = fs::remove_dir_all(&profile_path);
    result
}

async fn wait_for_devtools_port(profile_path: &Path, child: &mut Child) -> Result<u16, String> {
    let active_port_path = profile_path.join("DevToolsActivePort");
    let result = timeout(CHROME_START_TIMEOUT, async {
        loop {
            if let Some(status) = child
                .try_wait()
                .map_err(|error| format!("Failed to inspect browser process: {error}"))?
            {
                return Err(format!(
                    "Browser exited before opening the Douyin session ({status})"
                ));
            }

            if let Ok(content) = fs::read_to_string(&active_port_path) {
                if let Some(port) = content.lines().next().and_then(|line| line.parse().ok()) {
                    return Ok(port);
                }
            }
            sleep(Duration::from_millis(200)).await;
        }
    })
    .await;

    result.unwrap_or_else(|_| Err("Browser DevTools did not become ready".to_string()))
}

async fn stop_browser(child: &mut Child, pid: Option<u32>) {
    #[cfg(windows)]
    if let Some(pid) = pid {
        let _ = hidden_command("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .await;
    }

    #[cfg(not(windows))]
    let _ = child.kill().await;

    let _ = timeout(Duration::from_secs(3), child.wait()).await;
}

#[cfg(windows)]
fn find_browser() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    for (environment, relative) in [
        ("ProgramFiles", "Google\\Chrome\\Application\\chrome.exe"),
        (
            "ProgramFiles(x86)",
            "Google\\Chrome\\Application\\chrome.exe",
        ),
        ("LOCALAPPDATA", "Google\\Chrome\\Application\\chrome.exe"),
        (
            "ProgramFiles(x86)",
            "Microsoft\\Edge\\Application\\msedge.exe",
        ),
        ("ProgramFiles", "Microsoft\\Edge\\Application\\msedge.exe"),
    ] {
        if let Some(root) = std::env::var_os(environment) {
            candidates.push(PathBuf::from(root).join(relative));
        }
    }
    candidates.into_iter().find(|path| path.is_file())
}

#[cfg(target_os = "macos")]
fn find_browser() -> Option<PathBuf> {
    let mut candidates = vec![
        PathBuf::from("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"),
        PathBuf::from("/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"),
    ];
    if let Some(home) = dirs::home_dir() {
        candidates.push(home.join("Applications/Google Chrome.app/Contents/MacOS/Google Chrome"));
        candidates.push(home.join("Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"));
    }
    if let Some(browser) = candidates.into_iter().find(|path| path.is_file()) {
        return Some(browser);
    }

    ["google-chrome", "chromium", "microsoft-edge"]
        .into_iter()
        .find(|program| {
            std::process::Command::new(program)
                .arg("--version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        })
        .map(PathBuf::from)
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn find_browser() -> Option<PathBuf> {
    ["google-chrome", "chromium", "microsoft-edge"]
        .into_iter()
        .find(|program| {
            std::process::Command::new(program)
                .arg("--version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        })
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_douyin_hosts_only() {
        assert!(is_douyin_url("https://v.douyin.com/example/"));
        assert!(is_douyin_url("https://www.douyin.com/video/123"));
        assert!(!is_douyin_url("https://notdouyin.com/video/123"));
        assert!(!is_douyin_url("https://douyin.com.example/video/123"));
    }

    #[test]
    fn requires_a_non_empty_signature_cookie() {
        assert!(cookie_text_is_valid(
            ".douyin.com\tTRUE\t/\tTRUE\t0\ts_v_web_id\tverify_example"
        ));
        assert!(!cookie_text_is_valid(
            ".douyin.com\tTRUE\t/\tTRUE\t0\ts_v_web_id\t"
        ));
        assert!(!cookie_text_is_valid(
            ".douyin.com\tTRUE\t/\tTRUE\t0\tttwid\texample"
        ));
    }
}
