use std::env;
use url::Url;

const PROXY_ENV_KEYS: [&str; 6] = [
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
    "ALL_PROXY",
    "all_proxy",
];

pub fn resolve_updater_proxy(configured_proxy: &str) -> Option<String> {
    normalize_proxy_url(configured_proxy).or_else(detect_system_proxy)
}

pub fn normalize_proxy_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("http://{trimmed}")
    };

    let parsed = Url::parse(&candidate).ok()?;
    match parsed.scheme() {
        "http" | "https" | "socks5" | "socks5h" if parsed.host_str().is_some() => Some(candidate),
        _ => None,
    }
}

fn format_host_port(scheme: &str, host: &str, port: &str) -> Option<String> {
    let host = host.trim();
    let port: u16 = port.trim().parse().ok()?;
    if host.is_empty() || port == 0 {
        return None;
    }
    let formatted_host = if host.contains(':') && !(host.starts_with('[') && host.ends_with(']')) {
        format!("[{host}]")
    } else {
        host.to_string()
    };
    normalize_proxy_url(&format!("{scheme}://{formatted_host}:{port}"))
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn parse_macos_scutil_proxy(output: &str) -> Option<String> {
    let mut http_enable = false;
    let mut http_host = None;
    let mut http_port = None;

    let mut https_enable = false;
    let mut https_host = None;
    let mut https_port = None;

    let mut socks_enable = false;
    let mut socks_host = None;
    let mut socks_port = None;

    for line in output.lines() {
        let Some((raw_key, raw_value)) = line.split_once(':') else {
            continue;
        };
        let key = raw_key.trim();
        let value = raw_value.trim();
        match key {
            "HTTPEnable" => http_enable = value == "1",
            "HTTPProxy" => http_host = Some(value),
            "HTTPPort" => http_port = Some(value),
            "HTTPSEnable" => https_enable = value == "1",
            "HTTPSProxy" => https_host = Some(value),
            "HTTPSPort" => https_port = Some(value),
            "SOCKSEnable" => socks_enable = value == "1",
            "SOCKSProxy" => socks_host = Some(value),
            "SOCKSPort" => socks_port = Some(value),
            _ => {}
        }
    }

    if https_enable {
        if let (Some(host), Some(port)) = (https_host, https_port) {
            if let Some(url) = format_host_port("http", host, port) {
                return Some(url);
            }
        }
    }

    if http_enable {
        if let (Some(host), Some(port)) = (http_host, http_port) {
            if let Some(url) = format_host_port("http", host, port) {
                return Some(url);
            }
        }
    }

    if socks_enable {
        if let (Some(host), Some(port)) = (socks_host, socks_port) {
            if let Some(url) = format_host_port("socks5h", host, port) {
                return Some(url);
            }
        }
    }

    None
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn parse_windows_internet_settings(proxy_enable: bool, proxy_server: &str) -> Option<String> {
    if !proxy_enable {
        return None;
    }

    let trimmed = proxy_server.trim();
    if trimmed.is_empty() {
        return None;
    }

    if !trimmed.contains('=') {
        return normalize_proxy_url(trimmed);
    }

    let mut https_entry = None;
    let mut http_entry = None;
    let mut socks_entry = None;

    for part in trimmed.split(';') {
        let Some((scheme, value)) = part.split_once('=') else {
            continue;
        };
        let scheme = scheme.trim().to_ascii_lowercase();
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        match scheme.as_str() {
            "https" => https_entry = Some(value),
            "http" => http_entry = Some(value),
            "socks" | "socks5" => socks_entry = Some(value),
            _ => {}
        }
    }

    if let Some(value) = https_entry {
        if let Some(url) = normalize_proxy_url(value) {
            return Some(url);
        }
    }
    if let Some(value) = http_entry {
        if let Some(url) = normalize_proxy_url(value) {
            return Some(url);
        }
    }
    if let Some(value) = socks_entry {
        let candidate = if value.contains("://") {
            value.to_string()
        } else {
            format!("socks5h://{value}")
        };
        if let Some(url) = normalize_proxy_url(&candidate) {
            return Some(url);
        }
    }

    None
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn parse_windows_reg_query_output(output: &str) -> Option<String> {
    let mut proxy_enable = false;
    let mut proxy_server = None;

    for line in output.lines() {
        let trimmed = line.trim();
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }
        if parts[0].eq_ignore_ascii_case("ProxyEnable") {
            let value = parts[2].trim();
            proxy_enable = value == "0x1" || value == "1";
        } else if parts[0].eq_ignore_ascii_case("ProxyServer") {
            // Rejoin value after REG_SZ in case it contains spaces
            if let Some(reg_sz_pos) = trimmed.find(parts[1]) {
                let after_type = trimmed[reg_sz_pos + parts[1].len()..].trim();
                if !after_type.is_empty() {
                    proxy_server = Some(after_type);
                }
            }
        }
    }

    parse_windows_internet_settings(proxy_enable, proxy_server?)
}

fn detect_env_proxy() -> Option<String> {
    for key in PROXY_ENV_KEYS {
        if let Ok(value) = env::var(key) {
            if let Some(url) = normalize_proxy_url(&value) {
                return Some(url);
            }
        }
    }
    None
}

fn detect_system_proxy() -> Option<String> {
    if let Some(env_proxy) = detect_env_proxy() {
        return Some(env_proxy);
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = std::process::Command::new("/usr/sbin/scutil")
            .arg("--proxy")
            .output()
        {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                return parse_macos_scutil_proxy(&text);
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        if let Ok(output) = std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                return parse_windows_reg_query_output(&text);
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_explicit_and_bare_proxy_urls() {
        assert_eq!(
            normalize_proxy_url("127.0.0.1:7890"),
            Some("http://127.0.0.1:7890".to_string())
        );
        assert_eq!(
            normalize_proxy_url("  http://127.0.0.1:7890  "),
            Some("http://127.0.0.1:7890".to_string())
        );
        assert_eq!(
            normalize_proxy_url("socks5://127.0.0.1:1080"),
            Some("socks5://127.0.0.1:1080".to_string())
        );
        assert_eq!(normalize_proxy_url("   "), None);
        assert_eq!(normalize_proxy_url("ftp://127.0.0.1:21"), None);
    }

    #[test]
    fn prefers_configured_proxy_over_system_proxy() {
        assert_eq!(
            resolve_updater_proxy("http://127.0.0.1:9999"),
            Some("http://127.0.0.1:9999".to_string())
        );
    }

    #[test]
    fn parses_macos_scutil_https_http_and_socks_proxies() {
        let scutil_https = r#"
<dictionary> {
  HTTPEnable : 1
  HTTPPort : 7890
  HTTPProxy : 127.0.0.1
  HTTPSEnable : 1
  HTTPSPort : 7891
  HTTPSProxy : 127.0.0.1
  SOCKSEnable : 1
  SOCKSPort : 7892
  SOCKSProxy : 127.0.0.1
}
"#;
        assert_eq!(
            parse_macos_scutil_proxy(scutil_https),
            Some("http://127.0.0.1:7891".to_string())
        );

        let scutil_socks_only = r#"
<dictionary> {
  HTTPEnable : 0
  HTTPSEnable : 0
  SOCKSEnable : 1
  SOCKSPort : 1080
  SOCKSProxy : 127.0.0.1
}
"#;
        assert_eq!(
            parse_macos_scutil_proxy(scutil_socks_only),
            Some("socks5h://127.0.0.1:1080".to_string())
        );

        let scutil_disabled = r#"
<dictionary> {
  HTTPEnable : 0
  HTTPSEnable : 0
  SOCKSEnable : 0
}
"#;
        assert_eq!(parse_macos_scutil_proxy(scutil_disabled), None);
    }

    #[test]
    fn parses_windows_registry_proxy_settings() {
        let reg_single = r#"
HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Internet Settings
    ProxyEnable    REG_DWORD    0x1
    ProxyServer    REG_SZ    127.0.0.1:7890
"#;
        assert_eq!(
            parse_windows_reg_query_output(reg_single),
            Some("http://127.0.0.1:7890".to_string())
        );

        let reg_per_scheme = r#"
HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Internet Settings
    ProxyEnable    REG_DWORD    0x1
    ProxyServer    REG_SZ    http=127.0.0.1:7890;https=127.0.0.1:7891;socks=127.0.0.1:7892
"#;
        assert_eq!(
            parse_windows_reg_query_output(reg_per_scheme),
            Some("http://127.0.0.1:7891".to_string())
        );

        let reg_disabled = r#"
HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Internet Settings
    ProxyEnable    REG_DWORD    0x0
    ProxyServer    REG_SZ    127.0.0.1:7890
"#;
        assert_eq!(parse_windows_reg_query_output(reg_disabled), None);
    }
}
