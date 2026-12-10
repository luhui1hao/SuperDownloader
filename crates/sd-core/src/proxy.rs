use serde::{Deserialize, Serialize};
use std::env;
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProxyAction {
    Direct,
    Global,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProxyRule {
    pub pattern: String,
    pub action: ProxyAction,
    #[serde(default)]
    pub custom_proxy: String,
    #[serde(default = "default_rule_enabled")]
    pub enabled: bool,
}

fn default_rule_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProxyRoutingConfig {
    #[serde(default)]
    pub global_proxy: String,
    #[serde(default)]
    pub rules: Vec<ProxyRule>,
}

impl ProxyRoutingConfig {
    pub fn resolve_for_url(&self, raw_url: &str) -> String {
        let host = Url::parse(raw_url)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()));

        if let Some(host) = host {
            for rule in &self.rules {
                if !rule.enabled {
                    continue;
                }
                if domain_matches_pattern(&host, &rule.pattern) {
                    return match rule.action {
                        ProxyAction::Direct => String::new(),
                        ProxyAction::Global => normalize_proxy_url(&self.global_proxy)
                            .unwrap_or_else(|| self.global_proxy.trim().to_string()),
                        ProxyAction::Custom => normalize_proxy_url(&rule.custom_proxy)
                            .unwrap_or_else(|| rule.custom_proxy.trim().to_string()),
                    };
                }
            }
        }

        normalize_proxy_url(&self.global_proxy)
            .unwrap_or_else(|| self.global_proxy.trim().to_string())
    }
}

pub fn domain_matches_pattern(host: &str, raw_pattern: &str) -> bool {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    let pattern = raw_pattern
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .split('/')
        .next()
        .unwrap_or("")
        .trim()
        .trim_end_matches('.')
        .to_ascii_lowercase();

    if host.is_empty() || pattern.is_empty() {
        return false;
    }

    if pattern == "*" {
        return true;
    }

    if let Some(suffix) = pattern.strip_prefix("*.") {
        return host == suffix || host.ends_with(&format!(".{suffix}"));
    }

    host == pattern || host.ends_with(&format!(".{pattern}"))
}

pub fn builtin_cn_direct_preset() -> Vec<ProxyRule> {
    [
        "bilibili.com",
        "b23.tv",
        "bilivideo.com",
        "hdslb.com",
        "douyin.com",
        "iesdouyin.com",
        "douyinvod.com",
        "xiaohongshu.com",
        "xhslink.com",
        "xhscdn.com",
        "weibo.com",
        "weibo.cn",
        "sinaimg.cn",
        "kuaishou.com",
        "gifshow.com",
        "zhihu.com",
        "zhimg.com",
        "youku.com",
        "qq.com",
    ]
    .into_iter()
    .map(|pattern| ProxyRule {
        pattern: pattern.to_string(),
        action: ProxyAction::Direct,
        custom_proxy: String::new(),
        enabled: true,
    })
    .collect()
}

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

    #[test]
    fn resolves_per_site_proxy_routing_rules() {
        let mut rules = builtin_cn_direct_preset();
        rules.push(ProxyRule {
            pattern: "*.youtube.com".to_string(),
            action: ProxyAction::Custom,
            custom_proxy: "socks5://127.0.0.1:10808".to_string(),
            enabled: true,
        });
        let routing = ProxyRoutingConfig {
            global_proxy: "127.0.0.1:7890".to_string(),
            rules,
        };

        assert_eq!(
            routing.resolve_for_url("https://www.bilibili.com/video/BV1xx411c7mD"),
            ""
        );
        assert_eq!(
            routing.resolve_for_url("https://v.douyin.com/abc123/"),
            ""
        );
        assert_eq!(
            routing.resolve_for_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            "socks5://127.0.0.1:10808"
        );
        assert_eq!(
            routing.resolve_for_url("https://x.com/user/status/123456"),
            "http://127.0.0.1:7890"
        );
    }
}
