use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetscapeCookie {
    pub domain: String,
    pub include_subdomains: bool,
    pub path: String,
    pub secure: bool,
    pub expires: u64,
    pub name: String,
    pub value: String,
}

/// Parses a Netscape HTTP Cookie File (`cookies.txt`) into structured entries.
pub fn parse_netscape_cookies(content: &str) -> Vec<NetscapeCookie> {
    let mut cookies = Vec::new();
    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let line = if let Some(rest) = trimmed.strip_prefix("#HttpOnly_") {
            rest
        } else if trimmed.starts_with('#') {
            continue;
        } else {
            trimmed
        };

        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 7 {
            continue;
        }
        let name = parts[5].trim();
        if name.is_empty() {
            continue;
        }
        cookies.push(NetscapeCookie {
            domain: parts[0].trim().to_ascii_lowercase(),
            include_subdomains: parts[1].trim().eq_ignore_ascii_case("TRUE"),
            path: parts[2].trim().to_string(),
            secure: parts[3].trim().eq_ignore_ascii_case("TRUE"),
            expires: parts[4].trim().parse::<u64>().unwrap_or(0),
            name: name.to_string(),
            value: parts[6].trim().to_string(),
        });
    }
    cookies
}

/// Builds a `Cookie` request header string for `target_url` from a list of Netscape cookies.
pub fn cookie_header_for_url(cookies: &[NetscapeCookie], target_url: &str) -> Option<String> {
    let parsed = Url::parse(target_url).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    let req_path = parsed.path();
    let is_https = parsed.scheme().eq_ignore_ascii_case("https");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut pairs = Vec::new();
    for cookie in cookies {
        if cookie.secure && !is_https {
            continue;
        }
        if cookie.expires > 0 && cookie.expires < now {
            continue;
        }
        if !domain_matches(&host, &cookie.domain, cookie.include_subdomains) {
            continue;
        }
        if !path_matches(req_path, &cookie.path) {
            continue;
        }
        pairs.push(format!("{}={}", cookie.name, cookie.value));
    }

    if pairs.is_empty() {
        None
    } else {
        Some(pairs.join("; "))
    }
}

/// Extracts a named cookie value from a `Cookie` header string (`a=1; b=2`).
pub fn extract_cookie_value<'a>(cookie_header: &'a str, name: &str) -> Option<&'a str> {
    for part in cookie_header.split(';') {
        let Some((key, value)) = part.trim().split_once('=') else {
            continue;
        };
        if key.trim() == name {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    None
}

pub fn has_cookie(cookie_header: Option<&str>, name: &str) -> bool {
    cookie_header.is_some_and(|header| extract_cookie_value(header, name).is_some())
}

fn domain_matches(host: &str, cookie_domain: &str, include_subdomains: bool) -> bool {
    let normalized = cookie_domain.trim_start_matches('.');
    if normalized.is_empty() {
        return false;
    }
    if host == normalized {
        return true;
    }
    if include_subdomains || cookie_domain.starts_with('.') {
        return host.ends_with(&format!(".{normalized}"));
    }
    false
}

fn path_matches(req_path: &str, cookie_path: &str) -> bool {
    if cookie_path.is_empty() || cookie_path == "/" {
        return true;
    }
    let normalized_cookie = cookie_path.trim_end_matches('/');
    req_path == normalized_cookie
        || req_path
            .strip_prefix(normalized_cookie)
            .is_some_and(|rest| rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_netscape_cookies_and_matches_domain_and_path() {
        let content = "\
# Netscape HTTP Cookie File
#HttpOnly_.x.com\tTRUE\t/\tTRUE\t0\tauth_token\tsecret123
.x.com\tTRUE\t/\tTRUE\t0\tct0\tcsrf456
.x.com\tTRUE\t/\tTRUE\t1\texpired_token\told
.xiaohongshu.com\tTRUE\t/\tTRUE\t0\ta1\txhs_token
";
        let parsed = parse_netscape_cookies(content);
        assert_eq!(parsed.len(), 4);

        let x_header = cookie_header_for_url(&parsed, "https://x.com/user/status/123").unwrap();
        assert_eq!(x_header, "auth_token=secret123; ct0=csrf456");
        assert_eq!(extract_cookie_value(&x_header, "ct0"), Some("csrf456"));
        assert!(has_cookie(Some(&x_header), "auth_token"));
        assert!(!has_cookie(Some(&x_header), "expired_token"));

        // Secure cookie must not be sent over plain HTTP.
        assert_eq!(
            cookie_header_for_url(&parsed, "http://x.com/user/status/123"),
            None
        );

        let xhs_header =
            cookie_header_for_url(&parsed, "https://www.xiaohongshu.com/explore/abc").unwrap();
        assert_eq!(xhs_header, "a1=xhs_token");
    }
}
