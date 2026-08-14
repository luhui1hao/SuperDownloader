use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

const EXTENSION_ID: &str = "ddbacnjabnldknjepmocklfbheeogbim";
const HOST_NAME: &str = "com.luhui.super_downloader.cookie_host";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BridgeRequest {
    kind: String,
    cookies: Vec<BrowserCookie>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrowserCookie {
    domain: String,
    path: String,
    name: String,
    value: String,
    secure: bool,
    host_only: bool,
    expiration_date: Option<f64>,
}

#[derive(Debug, Serialize)]
struct BridgeResponse {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

fn main() {
    if let Err(error) = run() {
        let _ = writeln!(io::stderr(), "{HOST_NAME}: {error}");
    }
}

fn run() -> Result<(), String> {
    let origin = std::env::args().nth(1).unwrap_or_default();
    let expected_origin = format!("chrome-extension://{EXTENSION_ID}/");
    let expected_origin_without_slash = expected_origin.trim_end_matches('/');
    if origin != expected_origin && origin != expected_origin_without_slash {
        return Err("caller origin is not the SuperDownloader extension".to_string());
    }

    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    loop {
        let Some(payload) = read_message(&mut stdin).map_err(|error| error.to_string())? else {
            return Ok(());
        };

        let response = match serde_json::from_slice::<BridgeRequest>(&payload) {
            Ok(request) if request.kind == "youtubeCookies" => {
                match to_netscape(&request.cookies) {
                    Ok(content) => {
                        match tauri_app_lib::browser_cookies::write_cookie_file(&content) {
                            Ok(()) => BridgeResponse {
                                ok: true,
                                message: None,
                            },
                            Err(error) => BridgeResponse {
                                ok: false,
                                message: Some(format!("无法保存 Cookie 文件: {error}")),
                            },
                        }
                    }
                    Err(error) => BridgeResponse {
                        ok: false,
                        message: Some(error),
                    },
                }
            }
            Ok(_) => BridgeResponse {
                ok: false,
                message: Some("不支持的请求类型".to_string()),
            },
            Err(error) => BridgeResponse {
                ok: false,
                message: Some(format!("请求格式无效: {error}")),
            },
        };

        let encoded = serde_json::to_vec(&response).map_err(|error| error.to_string())?;
        write_message(&mut stdout, &encoded).map_err(|error| error.to_string())?;
    }
}

fn read_message(reader: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut length = [0u8; 4];
    match reader.read_exact(&mut length) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    let length = u32::from_le_bytes(length) as usize;
    if length > 64 * 1024 * 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "native message is too large",
        ));
    }
    let mut payload = vec![0u8; length];
    reader.read_exact(&mut payload)?;
    Ok(Some(payload))
}

fn write_message(writer: &mut impl Write, payload: &[u8]) -> io::Result<()> {
    let length = u32::try_from(payload.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "native response is too large"))?;
    writer.write_all(&length.to_le_bytes())?;
    writer.write_all(payload)?;
    writer.flush()
}

fn to_netscape(cookies: &[BrowserCookie]) -> Result<String, String> {
    let mut lines = Vec::new();
    for cookie in cookies {
        if !allowed_domain(&cookie.domain) || !allowed_cookie_name(&cookie.name) {
            continue;
        }
        if [&cookie.domain, &cookie.path, &cookie.name, &cookie.value]
            .iter()
            .any(|value| value.contains(['\t', '\r', '\n']))
        {
            continue;
        }

        let expiration = cookie
            .expiration_date
            .filter(|value| value.is_finite() && *value > 0.0)
            .map(|value| value.floor() as i64)
            .unwrap_or(0);
        lines.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
            cookie.domain,
            if cookie.host_only { "FALSE" } else { "TRUE" },
            cookie.path,
            if cookie.secure { "TRUE" } else { "FALSE" },
            expiration,
            cookie.name,
            cookie.value
        ));
    }

    if lines.is_empty() {
        return Err("没有找到可用的 YouTube 登录 Cookie".to_string());
    }

    Ok(format!(
        "# Netscape HTTP Cookie File\n# Generated by SuperDownloader. Keep this file private.\n{}\n",
        lines.join("\n")
    ))
}

fn allowed_domain(domain: &str) -> bool {
    let domain = domain.trim_start_matches('.').to_ascii_lowercase();
    domain == "youtube.com"
        || domain.ends_with(".youtube.com")
        || domain == "google.com"
        || domain.ends_with(".google.com")
        || domain == "googleusercontent.com"
        || domain.ends_with(".googleusercontent.com")
}

fn allowed_cookie_name(name: &str) -> bool {
    matches!(
        name,
        "SID"
            | "SSID"
            | "HSID"
            | "APISID"
            | "SAPISID"
            | "SIDCC"
            | "OSID"
            | "__Secure-OSID"
            | "__Secure-1PSID"
            | "__Secure-3PSID"
            | "__Secure-1PSIDTS"
            | "__Secure-3PSIDTS"
            | "__Secure-1PSIDCC"
            | "__Secure-3PSIDCC"
            | "__Secure-1PAPISID"
            | "__Secure-3PAPISID"
            | "LOGIN_INFO"
            | "PREF"
            | "SOCS"
            | "YSC"
            | "VISITOR_INFO1_LIVE"
            | "VISITOR_PRIVACY_METADATA"
            | "AEC"
            | "NID"
    )
}
