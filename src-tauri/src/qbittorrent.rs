use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use pbkdf2::pbkdf2_hmac;
use reqwest::{Client, StatusCode};
use serde::Deserialize;
use sha2::Sha512;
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

const API_USERNAME: &str = "superdownloader";
const PBKDF2_ITERATIONS: u32 = 100_000;
const DHT_BOOTSTRAP_NODES: &str =
    "67.215.246.10:6881,212.129.33.59:6881,87.98.162.88:6881,82.221.103.244:6881";

#[derive(Clone)]
pub struct QbittorrentClient {
    binary: Option<PathBuf>,
    http: Client,
    server: Arc<Mutex<Option<QbittorrentServer>>>,
}

struct QbittorrentServer {
    endpoint: String,
    process: Child,
}

#[derive(Debug, Clone, Deserialize)]
pub struct QbittorrentTaskStatus {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub progress: f64,
    #[serde(default)]
    pub dlspeed: u64,
    #[serde(default)]
    pub downloaded: u64,
    #[serde(default)]
    // qBittorrent reports -1 for an unknown size before magnet metadata arrives.
    pub size: i64,
    #[serde(default)]
    pub total_size: i64,
    #[serde(default)]
    pub content_path: Option<String>,
}

impl QbittorrentClient {
    pub fn new(binary: Option<PathBuf>) -> Self {
        let http = Client::builder()
            .cookie_store(true)
            .no_proxy()
            .build()
            .expect("failed to create qBittorrent HTTP client");
        Self {
            binary,
            http,
            server: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn add_magnet(&self, magnet: &str, directory: &str) -> Result<String, String> {
        let hash = magnet_info_hash(magnet)?;
        let endpoint = self.ensure_server().await?;
        let magnet = magnet_with_fallback_trackers(magnet);
        self.add_magnet_at_endpoint(&endpoint, &hash, magnet, directory)
            .await?;
        Ok(hash)
    }

    pub async fn add_torrent_file(
        &self,
        torrent_path: &Path,
        directory: &str,
    ) -> Result<(String, Option<String>), String> {
        let bytes = tokio::fs::read(torrent_path)
            .await
            .map_err(|error| format!("无法读取种子文件: {error}"))?;
        let meta = parse_torrent_file_metadata(&bytes)?;
        let endpoint = self.ensure_server().await?;
        self.add_cached_torrent_at_endpoint(&endpoint, &meta.info_hash, directory, torrent_path)
            .await?;
        Ok((meta.info_hash, meta.name))
    }

    pub async fn tell_status(&self, hash: &str) -> Result<Option<QbittorrentTaskStatus>, String> {
        let endpoint = self.ensure_server().await?;
        let response = self
            .http
            .get(format!("{endpoint}/api/v2/torrents/info"))
            .query(&[("hashes", hash)])
            .send()
            .await
            .map_err(|error| format!("qBittorrent request failed: {error}"))?
            .error_for_status()
            .map_err(|error| format!("qBittorrent request failed: {error}"))?;
        let mut tasks = response
            .json::<Vec<QbittorrentTaskStatus>>()
            .await
            .map_err(|error| format!("Invalid qBittorrent task status: {error}"))?;
        Ok(tasks.pop())
    }

    pub async fn pause(&self, hash: &str) -> Result<(), String> {
        let endpoint = self.ensure_server().await?;
        self.control_torrent(&endpoint, "torrents/stop", "torrents/pause", hash)
            .await
    }

    pub async fn resume(&self, hash: &str) -> Result<(), String> {
        let endpoint = self.ensure_server().await?;
        self.control_torrent(&endpoint, "torrents/start", "torrents/resume", hash)
            .await
    }

    pub async fn remove(&self, hash: &str) -> Result<(), String> {
        let endpoint = self.ensure_server().await?;
        self.post_form(
            &endpoint,
            "torrents/delete",
            vec![
                ("hashes", hash.to_string()),
                ("deleteFiles", "false".to_string()),
            ],
        )
        .await
    }

    pub async fn remove_if_running(&self, hash: &str, delete_files: bool) -> Result<bool, String> {
        let endpoint = {
            let server = self.server.lock().await;
            server.as_ref().map(|server| server.endpoint.clone())
        };
        let Some(endpoint) = endpoint else {
            return Ok(false);
        };
        self.post_form(
            &endpoint,
            "torrents/delete",
            vec![
                ("hashes", hash.to_string()),
                ("deleteFiles", delete_files.to_string()),
            ],
        )
        .await?;
        Ok(true)
    }

    pub async fn show_window(&self) -> Result<(), String> {
        self.ensure_server().await?;

        #[cfg(windows)]
        {
            let process_id = {
                let server = self.server.lock().await;
                server.as_ref().map(|server| server.process.id())
            };
            if let Some(process_id) = process_id {
                for _ in 0..40 {
                    if restore_process_window(process_id) {
                        return Ok(());
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            }
        }

        let binary = self
            .binary
            .as_ref()
            .filter(|path| path.is_file())
            .ok_or_else(|| "qBittorrent is not installed".to_string())?;
        let profile_path = qbittorrent_profile_path();
        let mut command = hidden_command(binary);
        clear_inherited_proxy_env(&mut command);
        command
            .arg(format!("--profile={}", profile_path.to_string_lossy()))
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
            .spawn()
            .map_err(|error| format!("Failed to show qBittorrent: {error}"))?;
        Ok(())
    }

    pub async fn pause_all(&self) -> Result<(), String> {
        let endpoint = {
            let server = self.server.lock().await;
            server.as_ref().map(|server| server.endpoint.clone())
        };
        if let Some(endpoint) = endpoint {
            self.control_torrent(&endpoint, "torrents/stop", "torrents/pause", "all")
                .await?;
        }
        Ok(())
    }

    pub async fn shutdown(&self) {
        let _ = self.pause_all().await;
        let mut server = self.server.lock().await;
        if let Some(mut server) = server.take() {
            let _ = server.process.kill();
            let _ = server.process.wait();
        }
    }

    async fn ensure_server(&self) -> Result<String, String> {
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
                "qBittorrent is not installed. Install it to use the enhanced BitTorrent engine."
                    .to_string()
            })?;
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|error| format!("Failed to reserve a local qBittorrent port: {error}"))?;
        let port = listener
            .local_addr()
            .map_err(|error| format!("Failed to read local qBittorrent port: {error}"))?
            .port();
        drop(listener);

        let profile_path = qbittorrent_profile_path();
        let password = uuid::Uuid::new_v4().simple().to_string();
        write_qbittorrent_config(&profile_path, port, &password)?;

        let mut command = hidden_command(binary);
        clear_inherited_proxy_env(&mut command);
        command
            .args([
                format!("--profile={}", profile_path.to_string_lossy()),
                format!("--webui-port={port}"),
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let process = command
            .spawn()
            .map_err(|error| format!("Failed to start qBittorrent: {error}"))?;
        let endpoint = format!("http://127.0.0.1:{port}");

        for _ in 0..50 {
            if self.login(&endpoint, &password).await.is_ok() {
                let mut server = self.server.lock().await;
                *server = Some(QbittorrentServer {
                    endpoint: endpoint.clone(),
                    process,
                });
                return Ok(endpoint);
            }
            tokio::time::sleep(Duration::from_millis(120)).await;
        }

        let mut process = process;
        let _ = process.kill();
        let _ = process.wait();
        Err("qBittorrent did not become ready".to_string())
    }

    async fn login(&self, endpoint: &str, password: &str) -> Result<(), String> {
        self.http
            .post(format!("{endpoint}/api/v2/auth/login"))
            .form(&[("username", API_USERNAME), ("password", password)])
            .send()
            .await
            .map_err(|error| format!("qBittorrent login failed: {error}"))?
            .error_for_status()
            .map_err(|error| format!("qBittorrent login failed: {error}"))?;
        Ok(())
    }

    async fn post_form(
        &self,
        endpoint: &str,
        action: &str,
        values: Vec<(&str, String)>,
    ) -> Result<(), String> {
        self.send_form(endpoint, action, values)
            .await?
            .error_for_status()
            .map_err(|error| format!("qBittorrent request failed: {error}"))?;
        Ok(())
    }

    async fn send_form(
        &self,
        endpoint: &str,
        action: &str,
        values: Vec<(&str, String)>,
    ) -> Result<reqwest::Response, String> {
        self.http
            .post(format!("{endpoint}/api/v2/{action}"))
            .form(&values)
            .send()
            .await
            .map_err(|error| format!("qBittorrent request failed: {error}"))
    }

    async fn control_torrent(
        &self,
        endpoint: &str,
        action: &str,
        legacy_action: &str,
        hash: &str,
    ) -> Result<(), String> {
        let values = vec![("hashes", hash.to_string())];
        let response = self.send_form(endpoint, action, values.clone()).await?;
        if response.status() == StatusCode::NOT_FOUND {
            return self.post_form(endpoint, legacy_action, values).await;
        }
        response
            .error_for_status()
            .map_err(|error| format!("qBittorrent request failed: {error}"))?;
        Ok(())
    }

    async fn add_magnet_at_endpoint(
        &self,
        endpoint: &str,
        hash: &str,
        magnet: String,
        directory: &str,
    ) -> Result<(), String> {
        let cached_torrent = Path::new(directory).join(format!("{hash}.torrent"));
        if cached_torrent.is_file() {
            let _ = self
                .post_form(
                    endpoint,
                    "torrents/delete",
                    vec![
                        ("hashes", hash.to_string()),
                        ("deleteFiles", "false".to_string()),
                    ],
                )
                .await;
            if self
                .add_cached_torrent_at_endpoint(endpoint, hash, directory, &cached_torrent)
                .await
                .is_ok()
            {
                return Ok(());
            }
        }

        let response = self
            .send_form(
                endpoint,
                "torrents/add",
                vec![
                    ("urls", magnet),
                    ("savepath", directory.to_string()),
                    ("autoTMM", "false".to_string()),
                    ("ratioLimit", "0".to_string()),
                    ("seedingTimeLimit", "0".to_string()),
                ],
            )
            .await?;
        if response.status() == StatusCode::CONFLICT {
            return self
                .control_torrent(endpoint, "torrents/start", "torrents/resume", hash)
                .await;
        }
        response
            .error_for_status()
            .map_err(|error| format!("qBittorrent request failed: {error}"))?;
        Ok(())
    }

    async fn add_cached_torrent_at_endpoint(
        &self,
        endpoint: &str,
        hash: &str,
        directory: &str,
        torrent_path: &Path,
    ) -> Result<(), String> {
        let torrent = tokio::fs::read(torrent_path)
            .await
            .map_err(|error| format!("Failed to read cached torrent metadata: {error}"))?;
        let torrent = reqwest::multipart::Part::bytes(torrent).file_name(format!("{hash}.torrent"));
        let form = reqwest::multipart::Form::new()
            .part("torrents", torrent)
            .text("savepath", directory.to_string())
            .text("autoTMM", "false")
            .text("ratioLimit", "0")
            .text("seedingTimeLimit", "0");
        self.http
            .post(format!("{endpoint}/api/v2/torrents/add"))
            .multipart(form)
            .send()
            .await
            .map_err(|error| format!("qBittorrent request failed: {error}"))?
            .error_for_status()
            .map_err(|error| format!("qBittorrent request failed: {error}"))?;
        Ok(())
    }
}

pub struct TorrentFileMetadata {
    pub info_hash: String,
    pub name: Option<String>,
}

pub fn parse_torrent_file_metadata(bytes: &[u8]) -> Result<TorrentFileMetadata, String> {
    if bytes.first() != Some(&b'd') {
        return Err("无效的 .torrent 种子文件".to_string());
    }
    let mut pos = 1;
    let mut info_span: Option<(usize, usize)> = None;
    while pos < bytes.len() && bytes[pos] != b'e' {
        let key = read_bencode_bytes(bytes, &mut pos)?;
        let value_start = pos;
        skip_bencode_value(bytes, &mut pos)?;
        let value_end = pos;
        if key == b"info" {
            info_span = Some((value_start, value_end));
            break;
        }
    }
    let Some((start, end)) = info_span else {
        return Err("种子文件缺少 info 元数据".to_string());
    };
    let info_bytes = &bytes[start..end];
    let info_hash = sha1_hex(info_bytes);
    let name = extract_info_dict_name(info_bytes);
    Ok(TorrentFileMetadata { info_hash, name })
}

fn read_bencode_bytes<'a>(data: &'a [u8], pos: &mut usize) -> Result<&'a [u8], String> {
    let colon = data[*pos..]
        .iter()
        .position(|byte| *byte == b':')
        .ok_or_else(|| "无效的种子文件编码".to_string())?;
    let len_str = std::str::from_utf8(&data[*pos..*pos + colon])
        .map_err(|_| "无效的种子文件编码".to_string())?;
    let len: usize = len_str
        .parse()
        .map_err(|_| "无效的种子文件编码".to_string())?;
    *pos += colon + 1;
    let end = pos
        .checked_add(len)
        .filter(|end| *end <= data.len())
        .ok_or_else(|| "种子文件数据已截断".to_string())?;
    let slice = &data[*pos..end];
    *pos = end;
    Ok(slice)
}

fn skip_bencode_value(data: &[u8], pos: &mut usize) -> Result<(), String> {
    let tag = *data
        .get(*pos)
        .ok_or_else(|| "种子文件数据已截断".to_string())?;
    match tag {
        b'i' => {
            *pos += 1;
            let end = data[*pos..]
                .iter()
                .position(|byte| *byte == b'e')
                .ok_or_else(|| "无效的种子整数编码".to_string())?;
            *pos += end + 1;
            Ok(())
        }
        b'l' => {
            *pos += 1;
            while *pos < data.len() && data[*pos] != b'e' {
                skip_bencode_value(data, pos)?;
            }
            if data.get(*pos) != Some(&b'e') {
                return Err("种子列表未正确闭合".to_string());
            }
            *pos += 1;
            Ok(())
        }
        b'd' => {
            *pos += 1;
            while *pos < data.len() && data[*pos] != b'e' {
                let _ = read_bencode_bytes(data, pos)?;
                skip_bencode_value(data, pos)?;
            }
            if data.get(*pos) != Some(&b'e') {
                return Err("种子字典未正确闭合".to_string());
            }
            *pos += 1;
            Ok(())
        }
        b'0'..=b'9' => {
            let _ = read_bencode_bytes(data, pos)?;
            Ok(())
        }
        _ => Err("不支持的种子文件格式".to_string()),
    }
}

fn extract_info_dict_name(info: &[u8]) -> Option<String> {
    if info.first() != Some(&b'd') {
        return None;
    }
    let mut pos = 1;
    let mut fallback_name = None;
    while pos < info.len() && info[pos] != b'e' {
        let key = read_bencode_bytes(info, &mut pos).ok()?;
        if key == b"name.utf-8" {
            let value = read_bencode_bytes(info, &mut pos).ok()?;
            let text = String::from_utf8_lossy(value).trim().to_string();
            if !text.is_empty() {
                return Some(text);
            }
        } else if key == b"name" {
            let value = read_bencode_bytes(info, &mut pos).ok()?;
            let text = String::from_utf8_lossy(value).trim().to_string();
            if !text.is_empty() {
                fallback_name = Some(text);
            }
        } else {
            skip_bencode_value(info, &mut pos).ok()?;
        }
    }
    fallback_name
}

fn sha1_hex(input: &[u8]) -> String {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xEFCD_AB89;
    let mut h2: u32 = 0x98BA_DCFE;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xC3D2_E1F0;

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(input.len() + 72);
    padded.extend_from_slice(input);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    format!("{h0:08x}{h1:08x}{h2:08x}{h3:08x}{h4:08x}")
}

fn write_qbittorrent_config(profile_path: &Path, port: u16, password: &str) -> Result<(), String> {
    let config_path = profile_path
        .join("qBittorrent")
        .join("config")
        .join("qBittorrent.ini");
    let parent = config_path
        .parent()
        .ok_or_else(|| "Invalid qBittorrent configuration path".to_string())?;
    std::fs::create_dir_all(parent).map_err(|error| {
        format!("Failed to create qBittorrent configuration directory: {error}")
    })?;
    std::fs::write(config_path, qbittorrent_config(port, password))
        .map_err(|error| format!("Failed to configure qBittorrent: {error}"))
}

fn qbittorrent_profile_path() -> PathBuf {
    crate::config::AppConfig::config_path().with_file_name("qbittorrent-engine")
}

fn qbittorrent_config(port: u16, password: &str) -> String {
    let salt = uuid::Uuid::new_v4();
    let mut hash = [0u8; 64];
    pbkdf2_hmac::<Sha512>(
        password.as_bytes(),
        salt.as_bytes(),
        PBKDF2_ITERATIONS,
        &mut hash,
    );
    let password_hash = format!(
        "{}:{}",
        STANDARD.encode(salt.as_bytes()),
        STANDARD.encode(hash)
    );

    format!(
        "[Preferences]\nGeneral\\CloseToTray=true\nGeneral\\ExitConfirm=false\nGeneral\\MinimizeToTray=true\nGeneral\\NoSplash=true\nGeneral\\StartMinimized=true\nAddNewTorrentDialog\\Enabled=false\nWebUI\\Address=127.0.0.1\nWebUI\\AuthSubnetWhitelistEnabled=false\nWebUI\\CSRFProtection=false\nWebUI\\Enabled=true\nWebUI\\HostHeaderValidation=false\nWebUI\\LocalHostAuth=false\nWebUI\\Password_PBKDF2={password_hash}\nWebUI\\Port={port}\nWebUI\\Username={API_USERNAME}\n\n[BitTorrent]\nSession\\DHTBootstrapNodes=\"{DHT_BOOTSTRAP_NODES}\"\nSession\\DHTEnabled=true\n\n[LegalNotice]\nAccepted=true\n"
    )
}

fn magnet_with_fallback_trackers(magnet: &str) -> String {
    let Ok(mut url) = url::Url::parse(magnet) else {
        return magnet.to_string();
    };
    if url
        .query_pairs()
        .any(|(key, value)| key.eq_ignore_ascii_case("tr") && !value.trim().is_empty())
    {
        return magnet.to_string();
    }
    {
        let mut query = url.query_pairs_mut();
        for tracker in FALLBACK_BT_TRACKERS {
            query.append_pair("tr", tracker);
        }
    }
    url.into()
}

fn magnet_info_hash(magnet: &str) -> Result<String, String> {
    let url = url::Url::parse(magnet).map_err(|error| format!("Invalid magnet link: {error}"))?;
    let info_hash = url
        .query_pairs()
        .find_map(|(key, value)| {
            key.eq_ignore_ascii_case("xt")
                .then(|| {
                    value
                        .strip_prefix("urn:btih:")
                        .or_else(|| value.strip_prefix("URN:BTIH:"))
                })
                .flatten()
                .map(str::to_string)
        })
        .ok_or_else(|| "Magnet link is missing a BitTorrent info hash".to_string())?;
    let info_hash = info_hash.trim();
    if info_hash.len() == 40 && info_hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Ok(info_hash.to_ascii_lowercase());
    }
    decode_base32_info_hash(info_hash)
}

fn decode_base32_info_hash(value: &str) -> Result<String, String> {
    if value.len() != 32 {
        return Err("Unsupported BitTorrent info hash format".to_string());
    }
    let mut output = Vec::with_capacity(20);
    let mut buffer = 0u32;
    let mut bits = 0u8;
    for character in value.bytes() {
        let digit = match character {
            b'A'..=b'Z' => character - b'A',
            b'a'..=b'z' => character - b'a',
            b'2'..=b'7' => character - b'2' + 26,
            _ => return Err("Unsupported BitTorrent info hash format".to_string()),
        };
        buffer = (buffer << 5) | u32::from(digit);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            output.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    if output.len() != 20 {
        return Err("Unsupported BitTorrent info hash format".to_string());
    }
    Ok(output.iter().map(|byte| format!("{byte:02x}")).collect())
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

#[cfg(windows)]
fn restore_process_window(process_id: u32) -> bool {
    use std::ptr::null_mut;
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
        SetForegroundWindow, ShowWindowAsync, SW_RESTORE,
    };

    struct WindowSearch {
        process_id: u32,
        window: HWND,
    }

    unsafe extern "system" fn find_window(window: HWND, search: LPARAM) -> BOOL {
        let search = &mut *(search as *mut WindowSearch);
        let mut window_process_id = 0;
        GetWindowThreadProcessId(window, &mut window_process_id);
        if window_process_id != search.process_id {
            return 1;
        }

        let title_length = GetWindowTextLengthW(window);
        if title_length <= 0 {
            return 1;
        }
        let mut title = vec![0u16; title_length as usize + 1];
        let copied = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
        if copied > 0
            && String::from_utf16_lossy(&title[..copied as usize]).starts_with("qBittorrent")
        {
            search.window = window;
        }
        1
    }

    let mut search = WindowSearch {
        process_id,
        window: null_mut(),
    };
    unsafe {
        EnumWindows(
            Some(find_window),
            (&mut search as *mut WindowSearch) as LPARAM,
        );
        if search.window.is_null() {
            return false;
        }
        ShowWindowAsync(search.window, SW_RESTORE);
        SetForegroundWindow(search.window);
    }
    true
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::mpsc;
    use std::thread;

    #[test]
    fn extracts_hex_and_base32_info_hashes() {
        assert_eq!(
            magnet_info_hash("magnet:?xt=urn:btih:309899871ccb32580aceb2a734b7f415fdb354a3")
                .unwrap(),
            "309899871ccb32580aceb2a734b7f415fdb354a3"
        );
        assert_eq!(
            magnet_info_hash("magnet:?xt=urn:btih:GAYTEMZUGU3DOOBZIFBEGRCFIZDUQSKK").unwrap(),
            "303132333435363738394142434445464748494a"
        );
    }

    #[test]
    fn uses_fallback_trackers_only_when_missing() {
        let fallback = magnet_with_fallback_trackers(
            "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567",
        );
        assert_eq!(
            url::Url::parse(&fallback)
                .unwrap()
                .query_pairs()
                .filter(|(key, _)| key.eq_ignore_ascii_case("tr"))
                .count(),
            FALLBACK_BT_TRACKERS.len()
        );

        let existing = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&tr=udp%3A%2F%2Ftracker.example%2Fannounce";
        assert_eq!(magnet_with_fallback_trackers(existing), existing);
    }

    #[test]
    fn config_binds_the_api_to_loopback_and_hashes_the_password() {
        let config = qbittorrent_config(47611, "test-password");

        assert!(config.contains("WebUI\\Address=127.0.0.1"));
        assert!(config.contains("WebUI\\Port=47611"));
        assert!(config.contains("WebUI\\Password_PBKDF2="));
        assert!(!config.contains("WebUI\\Password_PBKDF2=test-password"));
        assert!(config.contains("General\\StartMinimized=true"));
        assert!(config.contains("General\\MinimizeToTray=true"));
        assert!(config.contains("General\\NoSplash=true"));
        assert!(config.contains(
            "Session\\DHTBootstrapNodes=\"67.215.246.10:6881,212.129.33.59:6881,87.98.162.88:6881,82.221.103.244:6881\""
        ));
    }

    #[test]
    fn parses_pending_magnet_status_with_unknown_total_size() {
        let statuses = serde_json::from_str::<Vec<QbittorrentTaskStatus>>(
            r#"[{"name":"fixture","state":"queuedDL","progress":0.0,"dlspeed":0,"downloaded":0,"size":0,"total_size":-1,"content_path":""}]"#,
        )
        .expect("qBittorrent metadata-pending status should be readable");

        assert_eq!(statuses.len(), 1);
        assert_eq!(statuses[0].total_size, -1);
    }

    #[tokio::test]
    async fn uses_qbittorrent_five_control_routes_with_legacy_fallback() {
        let (endpoint, requests, server) = mock_qb_server(&["404 Not Found", "200 OK"]);
        let client = QbittorrentClient::new(None);

        client
            .control_torrent(
                &endpoint,
                "torrents/start",
                "torrents/resume",
                "fixture-hash",
            )
            .await
            .unwrap();

        assert_eq!(requests.recv().unwrap(), "/api/v2/torrents/start");
        assert_eq!(requests.recv().unwrap(), "/api/v2/torrents/resume");
        server.join().unwrap();
    }

    #[tokio::test]
    async fn starts_existing_torrent_when_add_reports_conflict() {
        let (endpoint, requests, server) = mock_qb_server(&["409 Conflict", "200 OK"]);
        let client = QbittorrentClient::new(None);

        client
            .add_magnet_at_endpoint(
                &endpoint,
                "fixture-hash",
                "magnet:?xt=urn:btih:fixture-hash".to_string(),
                "C:/Downloads",
            )
            .await
            .unwrap();

        assert_eq!(requests.recv().unwrap(), "/api/v2/torrents/add");
        assert_eq!(requests.recv().unwrap(), "/api/v2/torrents/start");
        server.join().unwrap();
    }

    #[tokio::test]
    async fn replaces_stalled_magnet_with_cached_torrent_metadata() {
        let hash = "309899871ccb32580aceb2a734b7f415fdb354a3";
        let directory = std::env::temp_dir().join(format!("qb-cache-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(
            directory.join(format!("{hash}.torrent")),
            b"torrent fixture",
        )
        .unwrap();
        let (endpoint, requests, server) = mock_qb_server(&["200 OK", "200 OK"]);
        let client = QbittorrentClient::new(None);

        client
            .add_magnet_at_endpoint(
                &endpoint,
                hash,
                format!("magnet:?xt=urn:btih:{hash}"),
                directory.to_str().unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(requests.recv().unwrap(), "/api/v2/torrents/delete");
        assert_eq!(requests.recv().unwrap(), "/api/v2/torrents/add");
        server.join().unwrap();
        std::fs::remove_dir_all(directory).unwrap();
    }

    fn mock_qb_server(
        statuses: &'static [&'static str],
    ) -> (String, mpsc::Receiver<String>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let (sender, receiver) = mpsc::channel();
        let server = thread::spawn(move || {
            for status in statuses {
                let (mut stream, _) = listener.accept().unwrap();
                let request = read_http_request(&mut stream);
                let path = request
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap()
                    .to_string();
                sender.send(path).unwrap();
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
            }
        });
        (endpoint, receiver, server)
    }

    fn read_http_request(stream: &mut std::net::TcpStream) -> String {
        let mut request = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
            let length = stream.read(&mut buffer).unwrap();
            if length == 0 {
                break;
            }
            request.extend_from_slice(&buffer[..length]);
            let Some(header_end) = request.windows(4).position(|part| part == b"\r\n\r\n") else {
                continue;
            };
            let header_end = header_end + 4;
            let headers = String::from_utf8_lossy(&request[..header_end]);
            let content_length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .and_then(|value| value.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            if request.len() >= header_end + content_length {
                break;
            }
        }
        String::from_utf8_lossy(&request).into_owned()
    }

    #[test]
    fn parses_bencoded_torrent_info_hash_and_name() {
        let info = b"d6:lengthi1234e4:name10:ubuntu.isoe";
        let mut torrent = Vec::new();
        torrent.extend_from_slice(b"d8:announce19:http://t.example/an4:info");
        torrent.extend_from_slice(info);
        torrent.push(b'e');

        let meta = parse_torrent_file_metadata(&torrent).unwrap();
        assert_eq!(meta.name.as_deref(), Some("ubuntu.iso"));
        assert_eq!(meta.info_hash.len(), 40);
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert!(parse_torrent_file_metadata(b"not-bencode").is_err());
    }
}
