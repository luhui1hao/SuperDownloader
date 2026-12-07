use base64::Engine;
use reqwest::Client;
use serde::Deserialize;
use serde_json::{json, Value};
use std::ffi::OsStr;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const FALLBACK_BT_TRACKERS: [&str; 3] = [
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://open.stealth.si:80/announce",
];

#[derive(Clone)]
pub struct Aria2Client {
    binary: Option<PathBuf>,
    http: Client,
    server: Arc<Mutex<Option<Aria2Server>>>,
}

struct Aria2Server {
    endpoint: Aria2Endpoint,
    process: Child,
}

#[derive(Clone)]
struct Aria2Endpoint {
    url: String,
    secret: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Aria2TaskStatus {
    pub status: String,
    #[serde(rename = "totalLength", deserialize_with = "deserialize_u64")]
    pub total_length: u64,
    #[serde(rename = "completedLength", deserialize_with = "deserialize_u64")]
    pub completed_length: u64,
    #[serde(rename = "downloadSpeed", deserialize_with = "deserialize_u64")]
    pub download_speed: u64,
    #[serde(rename = "errorMessage", default)]
    pub error_message: String,
    #[serde(rename = "followedBy", default)]
    pub followed_by: Vec<String>,
    #[serde(default)]
    pub files: Vec<Aria2File>,
    #[serde(default)]
    pub bittorrent: Option<Aria2BitTorrent>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Aria2File {
    pub path: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Aria2BitTorrent {
    #[serde(default)]
    pub info: Option<Aria2BitTorrentInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Aria2BitTorrentInfo {
    pub name: String,
}

impl Aria2Client {
    pub fn new(binary: Option<PathBuf>) -> Self {
        Self {
            binary,
            http: Client::new(),
            server: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn add_magnet(
        &self,
        magnet: &str,
        directory: &str,
        proxy: &str,
    ) -> Result<String, String> {
        let options = magnet_options(magnet, directory, proxy);
        let result = self
            .call("aria2.addUri", json!([[magnet], options]))
            .await?;
        result
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| "aria2 did not return a task identifier".to_string())
    }

    pub async fn add_torrent_file(
        &self,
        torrent_path: &Path,
        directory: &str,
        proxy: &str,
    ) -> Result<String, String> {
        let bytes = tokio::fs::read(torrent_path)
            .await
            .map_err(|error| format!("无法读取种子文件: {error}"))?;
        let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
        let mut options = json!({
            "dir": directory,
            "continue": "true",
            "file-allocation": "none",
            "seed-time": "0",
            "max-connection-per-server": "16",
            "split": "16",
            "min-split-size": "1M"
        });
        if !proxy.trim().is_empty() {
            options["all-proxy"] = json!(proxy.trim());
        }
        let result = self
            .call("aria2.addTorrent", json!([encoded, [], options]))
            .await?;
        result
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| "aria2 did not return a task identifier".to_string())
    }

    pub async fn tell_status(&self, gid: &str) -> Result<Aria2TaskStatus, String> {
        let result = self
            .call(
                "aria2.tellStatus",
                json!([
                    gid,
                    [
                        "status",
                        "totalLength",
                        "completedLength",
                        "downloadSpeed",
                        "errorMessage",
                        "followedBy",
                        "files",
                        "bittorrent"
                    ]
                ]),
            )
            .await?;
        serde_json::from_value(result)
            .map_err(|error| format!("Invalid aria2 task status: {error}"))
    }

    pub async fn pause(&self, gid: &str) -> Result<(), String> {
        self.call("aria2.forcePause", json!([gid])).await?;
        Ok(())
    }

    pub async fn resume(&self, gid: &str) -> Result<(), String> {
        self.call("aria2.unpause", json!([gid])).await?;
        Ok(())
    }

    pub async fn remove(&self, gid: &str) -> Result<(), String> {
        self.call("aria2.forceRemove", json!([gid])).await?;
        Ok(())
    }

    pub async fn pause_all(&self) -> Result<(), String> {
        let endpoint = {
            let server = self.server.lock().await;
            server.as_ref().map(|server| server.endpoint.clone())
        };
        if let Some(endpoint) = endpoint {
            self.call_endpoint(&endpoint, "aria2.forcePauseAll", json!([]))
                .await?;
        }
        Ok(())
    }

    pub async fn shutdown(&self) {
        let endpoint = {
            let server = self.server.lock().await;
            server.as_ref().map(|server| server.endpoint.clone())
        };
        if let Some(endpoint) = endpoint {
            let _ = self
                .call_endpoint(&endpoint, "aria2.saveSession", json!([]))
                .await;
            let _ = self
                .call_endpoint(&endpoint, "aria2.shutdown", json!([]))
                .await;
        }
        let mut server = self.server.lock().await;
        if let Some(mut server) = server.take() {
            let _ = server.process.kill();
            let _ = server.process.wait();
        }
    }

    async fn call(&self, method: &str, args: Value) -> Result<Value, String> {
        let endpoint = self.ensure_server().await?;
        self.call_endpoint(&endpoint, method, args).await
    }

    async fn ensure_server(&self) -> Result<Aria2Endpoint, String> {
        {
            let mut server = self.server.lock().await;
            if let Some(existing) = server.as_mut() {
                if existing.process.try_wait().ok().flatten().is_none() {
                    return Ok(existing.endpoint.clone());
                }
                server.take();
            }
        }

        let binary = self
            .binary
            .as_ref()
            .filter(|path| path.is_file())
            .ok_or_else(|| {
                "BitTorrent engine is unavailable. Prepare the bundled aria2 sidecar first."
                    .to_string()
            })?;
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|error| format!("Failed to reserve a local aria2 port: {error}"))?;
        let port = listener
            .local_addr()
            .map_err(|error| format!("Failed to read local aria2 port: {error}"))?
            .port();
        drop(listener);

        let secret = uuid::Uuid::new_v4().simple().to_string();
        let session_path = crate::config::AppConfig::config_path().with_file_name("aria2.session");
        let dht_path = crate::config::AppConfig::config_path().with_file_name("aria2.dht");
        if let Some(parent) = session_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Failed to create BitTorrent state directory: {error}"))?;
        }
        if !session_path.exists() {
            std::fs::write(&session_path, b"")
                .map_err(|error| format!("Failed to initialize BitTorrent session: {error}"))?;
        }
        let mut command = hidden_command(binary);
        clear_inherited_proxy_env(&mut command);
        command
            .args([
                "--enable-rpc=true",
                "--rpc-listen-all=false",
                &format!("--rpc-listen-port={port}"),
                &format!("--rpc-secret={secret}"),
                "--rpc-allow-origin-all=false",
                "--save-session-interval=30",
                &format!("--save-session={}", session_path.to_string_lossy()),
                &format!("--input-file={}", session_path.to_string_lossy()),
                &format!("--dht-file-path={}", dht_path.to_string_lossy()),
                "--enable-dht=true",
                "--enable-dht6=true",
                "--seed-time=0",
                "--file-allocation=none",
                "--console-log-level=warn",
                "--log-level=warn",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let process = command
            .spawn()
            .map_err(|error| format!("Failed to start BitTorrent engine: {error}"))?;
        let endpoint = Aria2Endpoint {
            url: format!("http://127.0.0.1:{port}/jsonrpc"),
            secret,
        };
        {
            let mut server = self.server.lock().await;
            *server = Some(Aria2Server {
                endpoint: endpoint.clone(),
                process,
            });
        }

        for _ in 0..25 {
            if self
                .call_endpoint(&endpoint, "aria2.getVersion", json!([]))
                .await
                .is_ok()
            {
                return Ok(endpoint);
            }
            tokio::time::sleep(Duration::from_millis(120)).await;
        }

        let mut server = self.server.lock().await;
        if let Some(mut server) = server.take() {
            let _ = server.process.kill();
            let _ = server.process.wait();
        }
        Err("BitTorrent engine did not become ready".to_string())
    }

    async fn call_endpoint(
        &self,
        endpoint: &Aria2Endpoint,
        method: &str,
        args: Value,
    ) -> Result<Value, String> {
        let mut params = vec![json!(format!("token:{}", endpoint.secret))];
        let args = args
            .as_array()
            .ok_or_else(|| "Invalid aria2 RPC arguments".to_string())?;
        params.extend(args.iter().cloned());
        let response = self
            .http
            .post(&endpoint.url)
            .json(&json!({
                "jsonrpc": "2.0",
                "id": "super-downloader",
                "method": method,
                "params": params,
            }))
            .send()
            .await
            .map_err(|error| format!("BitTorrent engine request failed: {error}"))?
            .error_for_status()
            .map_err(|error| format!("BitTorrent engine request failed: {error}"))?;
        let body: Value = response
            .json()
            .await
            .map_err(|error| format!("Invalid BitTorrent engine response: {error}"))?;
        if let Some(error) = body.get("error") {
            let message = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Unknown aria2 RPC error");
            return Err(format!("BitTorrent engine error: {message}"));
        }
        body.get("result")
            .cloned()
            .ok_or_else(|| "BitTorrent engine returned no result".to_string())
    }
}

fn hidden_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn magnet_options(magnet: &str, directory: &str, proxy: &str) -> Value {
    let mut options = json!({
        "dir": directory,
        "continue": "true",
        "file-allocation": "none",
        "seed-time": "0",
        "bt-save-metadata": "true",
        "bt-metadata-only": "false",
        "max-connection-per-server": "16",
        "split": "16",
        "min-split-size": "1M"
    });
    if !proxy.trim().is_empty() {
        options["all-proxy"] = json!(proxy.trim());
    }
    if !magnet_has_tracker(magnet) {
        options["bt-tracker"] = json!(FALLBACK_BT_TRACKERS.join(","));
    }
    options
}

fn magnet_has_tracker(magnet: &str) -> bool {
    url::Url::parse(magnet).ok().is_some_and(|url| {
        url.query_pairs()
            .any(|(key, value)| key.eq_ignore_ascii_case("tr") && !value.trim().is_empty())
    })
}

fn clear_inherited_proxy_env(command: &mut Command) {
    for name in [
        "ALL_PROXY",
        "all_proxy",
        "FTP_PROXY",
        "ftp_proxy",
        "HTTP_PROXY",
        "http_proxy",
        "HTTPS_PROXY",
        "https_proxy",
        "NO_PROXY",
        "no_proxy",
    ] {
        command.env_remove(name);
    }
}

fn deserialize_u64<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = String::deserialize(deserializer)?;
    Ok(value.parse().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_aria2_status_numbers_and_metadata() {
        let status: Aria2TaskStatus = serde_json::from_value(json!({
            "status": "active",
            "totalLength": "1024",
            "completedLength": "512",
            "downloadSpeed": "128",
            "errorMessage": "",
            "followedBy": ["content-gid"],
            "files": [{ "path": "C:/Downloads/example.iso" }],
            "bittorrent": { "info": { "name": "example.iso" } }
        }))
        .unwrap();

        assert_eq!(status.total_length, 1024);
        assert_eq!(status.completed_length, 512);
        assert_eq!(status.download_speed, 128);
        assert_eq!(status.followed_by, ["content-gid"]);
        assert_eq!(status.bittorrent.unwrap().info.unwrap().name, "example.iso");
    }

    #[test]
    fn magnet_options_only_use_an_explicit_proxy() {
        let magnet = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567";
        let without_proxy = magnet_options(magnet, "C:/Downloads", "  ");
        assert!(without_proxy.get("all-proxy").is_none());

        let with_proxy = magnet_options(magnet, "C:/Downloads", "http://127.0.0.1:7890");
        assert_eq!(
            with_proxy.get("all-proxy").and_then(Value::as_str),
            Some("http://127.0.0.1:7890")
        );
    }

    #[test]
    fn adds_fallback_trackers_only_when_the_magnet_has_none() {
        let without_tracker = magnet_options(
            "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567",
            "C:/Downloads",
            "",
        );
        assert!(without_tracker.get("bt-tracker").is_some());

        let with_tracker = magnet_options(
            "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&tr=udp%3A%2F%2Ftracker.example%3A80%2Fannounce",
            "C:/Downloads",
            "",
        );
        assert!(with_tracker.get("bt-tracker").is_none());
    }

    #[test]
    fn removes_inherited_proxy_environment() {
        let mut command = Command::new("aria2c");
        command.env("HTTP_PROXY", "http://127.0.0.1:7890");
        clear_inherited_proxy_env(&mut command);

        assert!(command
            .get_envs()
            .any(|(name, value)| { name == OsStr::new("HTTP_PROXY") && value.is_none() }));
    }
}
