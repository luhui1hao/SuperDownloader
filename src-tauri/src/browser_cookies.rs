use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const COOKIE_FILE_NAME: &str = "youtube-browser-cookies.txt";
pub const INSTAGRAM_COOKIE_FILE_NAME: &str = "instagram-browser-cookies.txt";
pub const TWITTER_COOKIE_FILE_NAME: &str = "twitter-browser-cookies.txt";
const REDDIT_COOKIE_FILE_NAME: &str = "reddit-browser-cookies.txt";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CookieSite {
    YouTube,
    Instagram,
    Twitter,
    Reddit,
}

impl CookieSite {
    pub fn from_request_kind(kind: &str) -> Option<Self> {
        match kind {
            "youtubeCookies" => Some(Self::YouTube),
            "instagramCookies" => Some(Self::Instagram),
            "twitterCookies" => Some(Self::Twitter),
            "redditCookies" => Some(Self::Reddit),
            _ => None,
        }
    }

    pub(crate) fn from_url(value: &str) -> Option<Self> {
        let url = url::Url::parse(value).ok()?;
        let host = url.host_str()?;
        if host == "youtu.be" || host == "youtube.com" || host.ends_with(".youtube.com") {
            Some(Self::YouTube)
        } else if host == "instagram.com" || host.ends_with(".instagram.com") {
            Some(Self::Instagram)
        } else if host == "reddit.com" || host.ends_with(".reddit.com") {
            Some(Self::Reddit)
        } else if ["x.com", "twitter.com"]
            .iter()
            .any(|base| host == *base || host.ends_with(&format!(".{base}")))
        {
            Some(Self::Twitter)
        } else {
            None
        }
    }

    fn file_name(self) -> &'static str {
        match self {
            Self::YouTube => COOKIE_FILE_NAME,
            Self::Instagram => INSTAGRAM_COOKIE_FILE_NAME,
            Self::Twitter => TWITTER_COOKIE_FILE_NAME,
            Self::Reddit => REDDIT_COOKIE_FILE_NAME,
        }
    }

    pub fn accepts_domain(self, domain: &str) -> bool {
        let domain = domain.trim_start_matches('.').to_ascii_lowercase();
        let bases: &[&str] = match self {
            Self::YouTube => &["youtube.com", "google.com", "googleusercontent.com"],
            Self::Instagram => &["instagram.com"],
            Self::Twitter => &["x.com"],
            Self::Reddit => &["reddit.com"],
        };
        bases
            .iter()
            .any(|base| domain == *base || domain.ends_with(&format!(".{base}")))
    }

    pub fn accepts_cookie(self, name: &str) -> bool {
        match self {
            Self::Twitter => matches!(name, "auth_token" | "ct0"),
            Self::Reddit => name == "reddit_session",
            Self::Instagram => matches!(
                name,
                "sessionid" | "ds_user_id" | "csrftoken" | "ig_did" | "mid" | "rur" | "datr"
            ),
            Self::YouTube => matches!(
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
            ),
        }
    }
}

pub fn cookie_file_path() -> PathBuf {
    crate::config::AppConfig::config_path().with_file_name(COOKIE_FILE_NAME)
}

pub fn existing_cookie_file_for_url(url: &str) -> Option<PathBuf> {
    existing_cookie_file_for_browser(url, None)
}

pub fn existing_cookie_file_for_browser(url: &str, browser: Option<&str>) -> Option<PathBuf> {
    if matches!(browser, Some("edge" | "firefox")) {
        return None;
    }
    let site = CookieSite::from_url(url)?;
    let path = crate::config::AppConfig::config_path().with_file_name(site.file_name());
    let content = fs::read_to_string(&path).ok()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    cookie_text_is_usable(site, &content, now).then_some(path)
}

pub fn write_cookie_file(content: &str) -> std::io::Result<()> {
    write_cookie_file_for_site(CookieSite::YouTube, content)
}

pub fn write_cookie_file_for_site(site: CookieSite, content: &str) -> std::io::Result<()> {
    let path = crate::config::AppConfig::config_path().with_file_name(site.file_name());
    crate::atomic_file::write(&path, content.as_bytes())
}

fn cookie_text_is_usable(site: CookieSite, content: &str, now: u64) -> bool {
    if site == CookieSite::Twitter {
        // X needs both the login token and CSRF token. Reject logged-out,
        // incomplete and expired snapshots instead of retrying with them.
        return content.starts_with("# Netscape HTTP Cookie File")
            && ["auth_token", "ct0"].iter().all(|required| {
                content.lines().any(|line| {
                    let line = line.strip_prefix("#HttpOnly_").unwrap_or(line);
                    let fields: Vec<_> = line.split('\t').collect();
                    !line.starts_with('#')
                        && fields.len() == 7
                        && site.accepts_domain(fields[0])
                        && fields[5] == *required
                        && !fields[6].is_empty()
                        && fields[4]
                            .parse::<u64>()
                            .is_ok_and(|expiration| expiration == 0 || expiration > now)
                })
            });
    }
    content.starts_with("# Netscape HTTP Cookie File")
        && content.lines().any(|line| {
            let line = line.strip_prefix("#HttpOnly_").unwrap_or(line);
            if line.starts_with('#') {
                return false;
            }
            let fields: Vec<_> = line.split('\t').collect();
            fields.len() == 7
                && site.accepts_domain(fields[0])
                && site.accepts_cookie(fields[5])
                && (site != CookieSite::Instagram || fields[5] == "sessionid")
                && !fields[6].is_empty()
                && fields[4]
                    .parse::<u64>()
                    .is_ok_and(|expiration| expiration == 0 || expiration > now)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reddit_share_links_use_only_an_active_reddit_session() {
        let site = CookieSite::from_request_kind("redditCookies").unwrap();
        let url = "https://www.reddit.com/r/BeAmazed/s/hZqJzJnDfF";
        assert_eq!(CookieSite::from_url(url), Some(site));
        assert_eq!(
            CookieSite::from_url("https://reddit.com.evil.example/"),
            None
        );
        assert_eq!(site.file_name(), "reddit-browser-cookies.txt");
        assert!(existing_cookie_file_for_browser(url, Some("firefox")).is_none());

        let header = "# Netscape HTTP Cookie File\n";
        let session = "#HttpOnly_.reddit.com\tTRUE\t/\tTRUE\t200\treddit_session\tfixture\n";
        assert!(cookie_text_is_usable(
            site,
            &format!("{header}{session}"),
            100
        ));
        assert!(!cookie_text_is_usable(
            site,
            &format!("{header}{session}"),
            200
        ));
        assert!(!cookie_text_is_usable(site, header, 100));
        assert!(!cookie_text_is_usable(
            site,
            &format!("{header}{}", session.replace("reddit_session", "loid")),
            100
        ));
    }

    #[test]
    fn x_session_requires_both_current_tokens_and_uses_an_isolated_file() {
        let site = CookieSite::from_request_kind("twitterCookies").unwrap();
        for url in [
            "https://x.com/user/status/123",
            "https://twitter.com/user/status/123",
        ] {
            assert_eq!(CookieSite::from_url(url), Some(site));
        }
        assert_eq!(CookieSite::from_url("https://x.com.evil.example/"), None);
        assert_eq!(site.file_name(), "twitter-browser-cookies.txt");
        let header = "# Netscape HTTP Cookie File\n";
        let auth = "#HttpOnly_.x.com\tTRUE\t/\tTRUE\t200\tauth_token\tfixture\n";
        let csrf = ".x.com\tTRUE\t/\tTRUE\t200\tct0\tfixture\n";
        assert!(cookie_text_is_usable(
            site,
            &format!("{header}{auth}{csrf}"),
            100
        ));
        assert!(!cookie_text_is_usable(
            site,
            &format!("{header}{auth}{csrf}"),
            201
        ));
        assert!(!cookie_text_is_usable(
            site,
            &format!("{header}{auth}"),
            100
        ));
        assert!(!cookie_text_is_usable(
            site,
            &format!("{header}{csrf}"),
            100
        ));
        assert!(!cookie_text_is_usable(site, header, 100));
        let foreign = format!("{header}{auth}{csrf}").replace(".x.com", ".x.com.evil.example");
        assert!(!cookie_text_is_usable(site, &foreign, 100));
        assert!(!site.accepts_cookie("tracking"));
    }

    #[test]
    fn selects_a_separate_bridge_file_for_each_supported_site() {
        assert_eq!(
            CookieSite::from_url("https://www.youtube.com/shorts/example"),
            Some(CookieSite::YouTube)
        );
        assert_eq!(
            CookieSite::from_url("https://youtu.be/example"),
            Some(CookieSite::YouTube)
        );
        assert_eq!(
            CookieSite::from_url("https://www.instagram.com/p/DdWYGcgzWjW/"),
            Some(CookieSite::Instagram)
        );
        assert_eq!(CookieSite::from_url("https://www.google.com/"), None);
        assert_eq!(
            CookieSite::from_url("https://instagram.com.evil.example/p/1"),
            None
        );
        assert_ne!(
            CookieSite::Instagram.file_name(),
            CookieSite::YouTube.file_name()
        );
    }

    #[test]
    fn instagram_requires_a_current_nonempty_login_cookie() {
        let header = "# Netscape HTTP Cookie File\n";
        let session = ".instagram.com\tTRUE\t/\tTRUE\t200\tsessionid\tfixture\n";
        assert!(cookie_text_is_usable(
            CookieSite::Instagram,
            &format!("{header}{session}"),
            100
        ));
        assert!(!cookie_text_is_usable(
            CookieSite::Instagram,
            &format!("{header}{session}"),
            201
        ));
        assert!(!cookie_text_is_usable(CookieSite::Instagram, header, 100));
        assert!(!cookie_text_is_usable(
            CookieSite::Instagram,
            &format!("{header}.instagram.com\tTRUE\t/\tTRUE\t0\tcsrftoken\tfixture\n"),
            100
        ));
        assert!(!cookie_text_is_usable(
            CookieSite::Instagram,
            &format!("{header}.instagram.com\tTRUE\t/\tTRUE\t0\tsessionid\t\n"),
            100
        ));
        assert!(cookie_text_is_usable(
            CookieSite::Instagram,
            &format!("{header}#HttpOnly_{session}"),
            100
        ));
    }

    #[test]
    fn browser_selection_and_foreign_cookies_do_not_use_the_chrome_bridge() {
        let url = "https://www.instagram.com/p/DdWYGcgzWjW/";
        assert!(existing_cookie_file_for_browser(url, Some("firefox")).is_none());
        assert!(existing_cookie_file_for_browser(url, Some("edge")).is_none());
        let youtube = "# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\t0\tSID\tfixture\n";
        assert!(cookie_text_is_usable(CookieSite::YouTube, youtube, 100));
        assert!(!cookie_text_is_usable(CookieSite::Instagram, youtube, 100));
    }
}
