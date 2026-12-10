use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const COOKIE_FILE_NAME: &str = "youtube-browser-cookies.txt";
pub const INSTAGRAM_COOKIE_FILE_NAME: &str = "instagram-browser-cookies.txt";
pub const TWITTER_COOKIE_FILE_NAME: &str = "twitter-browser-cookies.txt";
const REDDIT_COOKIE_FILE_NAME: &str = "reddit-browser-cookies.txt";
const BILIBILI_COOKIE_FILE_NAME: &str = "bilibili-browser-cookies.txt";
const DOUYIN_COOKIE_FILE_NAME: &str = "douyin-browser-cookies.txt";
const XIAOHONGSHU_COOKIE_FILE_NAME: &str = "xiaohongshu-browser-cookies.txt";
const THREADS_COOKIE_FILE_NAME: &str = "threads-browser-cookies.txt";
const WEIBO_COOKIE_FILE_NAME: &str = "weibo-browser-cookies.txt";
const TIKTOK_COOKIE_FILE_NAME: &str = "tiktok-browser-cookies.txt";
const KUAISHOU_COOKIE_FILE_NAME: &str = "kuaishou-browser-cookies.txt";
const PINTEREST_COOKIE_FILE_NAME: &str = "pinterest-browser-cookies.txt";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CookieSite {
    YouTube,
    Instagram,
    Twitter,
    Reddit,
    Bilibili,
    Douyin,
    Xiaohongshu,
    Threads,
    Weibo,
    TikTok,
    Kuaishou,
    Pinterest,
}

impl CookieSite {
    pub fn from_request_kind(kind: &str) -> Option<Self> {
        match kind {
            "youtubeCookies" => Some(Self::YouTube),
            "instagramCookies" => Some(Self::Instagram),
            "twitterCookies" => Some(Self::Twitter),
            "redditCookies" => Some(Self::Reddit),
            "bilibiliCookies" => Some(Self::Bilibili),
            "douyinCookies" => Some(Self::Douyin),
            "xiaohongshuCookies" => Some(Self::Xiaohongshu),
            "threadsCookies" => Some(Self::Threads),
            "weiboCookies" => Some(Self::Weibo),
            "tiktokCookies" => Some(Self::TikTok),
            "kuaishouCookies" => Some(Self::Kuaishou),
            "pinterestCookies" => Some(Self::Pinterest),
            _ => None,
        }
    }

    pub(crate) fn from_url(value: &str) -> Option<Self> {
        let url = url::Url::parse(value).ok()?;
        let host = url.host_str()?.to_ascii_lowercase();
        let matches_any = |bases: &[&str]| {
            bases
                .iter()
                .any(|base| host == *base || host.ends_with(&format!(".{base}")))
        };
        if host == "youtu.be" || matches_any(&["youtube.com"]) {
            Some(Self::YouTube)
        } else if matches_any(&["instagram.com"]) {
            Some(Self::Instagram)
        } else if matches_any(&["reddit.com"]) {
            Some(Self::Reddit)
        } else if matches_any(&["x.com", "twitter.com"]) {
            Some(Self::Twitter)
        } else if matches_any(&["bilibili.com", "b23.tv"]) {
            Some(Self::Bilibili)
        } else if matches_any(&["douyin.com", "iesdouyin.com"]) {
            Some(Self::Douyin)
        } else if matches_any(&["xiaohongshu.com", "xhslink.com", "xhslink.cn"]) {
            Some(Self::Xiaohongshu)
        } else if matches_any(&["threads.net", "threads.com"]) {
            Some(Self::Threads)
        } else if matches_any(&["weibo.com", "weibo.cn"]) {
            Some(Self::Weibo)
        } else if matches_any(&["tiktok.com"]) {
            Some(Self::TikTok)
        } else if matches_any(&["kuaishou.com", "gifshow.com", "chenzhongtech.com"]) {
            Some(Self::Kuaishou)
        } else if matches_any(&["pinterest.com", "pin.it"]) {
            Some(Self::Pinterest)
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
            Self::Bilibili => BILIBILI_COOKIE_FILE_NAME,
            Self::Douyin => DOUYIN_COOKIE_FILE_NAME,
            Self::Xiaohongshu => XIAOHONGSHU_COOKIE_FILE_NAME,
            Self::Threads => THREADS_COOKIE_FILE_NAME,
            Self::Weibo => WEIBO_COOKIE_FILE_NAME,
            Self::TikTok => TIKTOK_COOKIE_FILE_NAME,
            Self::Kuaishou => KUAISHOU_COOKIE_FILE_NAME,
            Self::Pinterest => PINTEREST_COOKIE_FILE_NAME,
        }
    }

    pub fn accepts_domain(self, domain: &str) -> bool {
        let domain = domain.trim_start_matches('.').to_ascii_lowercase();
        let bases: &[&str] = match self {
            Self::YouTube => &["youtube.com", "google.com", "googleusercontent.com"],
            Self::Instagram => &["instagram.com"],
            Self::Twitter => &["x.com"],
            Self::Reddit => &["reddit.com"],
            Self::Bilibili => &["bilibili.com"],
            Self::Douyin => &["douyin.com", "iesdouyin.com"],
            Self::Xiaohongshu => &["xiaohongshu.com"],
            Self::Threads => &["threads.net", "threads.com"],
            Self::Weibo => &["weibo.com", "weibo.cn", "sina.com.cn"],
            Self::TikTok => &["tiktok.com"],
            Self::Kuaishou => &["kuaishou.com", "gifshow.com", "chenzhongtech.com"],
            Self::Pinterest => &["pinterest.com"],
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
            Self::Bilibili => matches!(
                name,
                "SESSDATA"
                    | "bili_jct"
                    | "DedeUserID"
                    | "DedeUserID__ckMd5"
                    | "buvid3"
                    | "buvid4"
                    | "b_nut"
                    | "CURRENT_FNVAL"
                    | "CURRENT_QUALITY"
                    | "rpdid"
                    | "PVID"
                    | "sid"
            ),
            Self::Douyin => matches!(
                name,
                "sessionid"
                    | "sessionid_ss"
                    | "ttwid"
                    | "msToken"
                    | "odin_tt"
                    | "passport_csrf_token"
                    | "passport_csrf_token_default"
                    | "s_v_web_id"
                    | "uid_tt"
                    | "uid_tt_ss"
                    | "sid_tt"
                    | "sid_guard"
                    | "UIFID"
                    | "UIFID_TEMP"
                    | "__ac_nonce"
                    | "__ac_signature"
            ),
            Self::Xiaohongshu => matches!(
                name,
                "a1" | "web_session"
                    | "webId"
                    | "gid"
                    | "xsecappid"
                    | "loadts"
                    | "webBuild"
                    | "abRequestId"
                    | "unread"
            ),
            Self::Threads => matches!(
                name,
                "sessionid" | "ds_user_id" | "csrftoken" | "ig_did" | "mid" | "rur" | "datr"
            ),
            Self::Weibo => matches!(
                name,
                "SUB"
                    | "SUBP"
                    | "SSOLoginState"
                    | "ALF"
                    | "SCF"
                    | "XSRF-TOKEN"
                    | "WBPSESS"
                    | "MLOGIN"
                    | "_T_WM"
                    | "M_WEIBOCN_PARAMS"
            ),
            Self::TikTok => matches!(
                name,
                "sessionid"
                    | "sessionid_ss"
                    | "sid_tt"
                    | "sid_guard"
                    | "uid_tt"
                    | "uid_tt_ss"
                    | "tt_csrf_token"
                    | "ttwid"
                    | "msToken"
                    | "odin_tt"
                    | "passport_csrf_token"
                    | "s_v_web_id"
            ),
            Self::Kuaishou => matches!(
                name,
                "kuaishou.server.web_st"
                    | "kuaishou.server.web_ph"
                    | "passToken"
                    | "userId"
                    | "did"
                    | "didv"
                    | "kpf"
                    | "kpn"
                    | "clientid"
            ),
            Self::Pinterest => matches!(
                name,
                "_pinterest_sess" | "_auth" | "csrftoken" | "_routing_id"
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

pub fn cookie_file_path_for_site(site: CookieSite) -> PathBuf {
    crate::config::AppConfig::config_path().with_file_name(site.file_name())
}

pub fn cookie_text_is_usable_now(site: CookieSite, content: &str) -> bool {
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return false;
    };
    cookie_text_is_usable(site, content, now.as_secs())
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

fn has_active_cookie(site: CookieSite, content: &str, now: u64, cookie_name: &str) -> bool {
    content.lines().any(|line| {
        let line = line.strip_prefix("#HttpOnly_").unwrap_or(line);
        let fields: Vec<_> = line.split('\t').collect();
        !line.starts_with('#')
            && fields.len() == 7
            && site.accepts_domain(fields[0])
            && fields[5] == cookie_name
            && !fields[6].is_empty()
            && fields[4]
                .parse::<u64>()
                .is_ok_and(|expiration| expiration == 0 || expiration > now)
    })
}

fn has_active_cookie_value(
    site: CookieSite,
    content: &str,
    now: u64,
    cookie_name: &str,
    expected_value: &str,
) -> bool {
    content.lines().any(|line| {
        let line = line.strip_prefix("#HttpOnly_").unwrap_or(line);
        let fields: Vec<_> = line.split('\t').collect();
        !line.starts_with('#')
            && fields.len() == 7
            && site.accepts_domain(fields[0])
            && fields[5] == cookie_name
            && fields[6].trim() == expected_value
            && fields[4]
                .parse::<u64>()
                .is_ok_and(|expiration| expiration == 0 || expiration > now)
    })
}

fn cookie_text_is_usable(site: CookieSite, content: &str, now: u64) -> bool {
    if !content.starts_with("# Netscape HTTP Cookie File") {
        return false;
    }
    match site {
        CookieSite::Twitter => {
            // X needs both the login token and CSRF token. Reject logged-out,
            // incomplete and expired snapshots instead of retrying with them.
            has_active_cookie(site, content, now, "auth_token")
                && has_active_cookie(site, content, now, "ct0")
        }
        CookieSite::Instagram | CookieSite::Threads => {
            has_active_cookie(site, content, now, "sessionid")
        }
        CookieSite::Bilibili => has_active_cookie(site, content, now, "SESSDATA"),
        CookieSite::Douyin => {
            has_active_cookie(site, content, now, "sessionid")
                || has_active_cookie(site, content, now, "sessionid_ss")
                || (has_active_cookie(site, content, now, "ttwid")
                    && has_active_cookie(site, content, now, "odin_tt"))
        }
        CookieSite::Xiaohongshu => {
            has_active_cookie(site, content, now, "web_session")
                || (has_active_cookie(site, content, now, "a1")
                    && has_active_cookie(site, content, now, "webId"))
        }
        CookieSite::Weibo => has_active_cookie(site, content, now, "SUB"),
        CookieSite::TikTok => {
            has_active_cookie(site, content, now, "sessionid")
                || has_active_cookie(site, content, now, "sessionid_ss")
                || has_active_cookie(site, content, now, "sid_tt")
        }
        CookieSite::Kuaishou => {
            has_active_cookie(site, content, now, "kuaishou.server.web_st")
                || has_active_cookie(site, content, now, "passToken")
                || has_active_cookie(site, content, now, "userId")
        }
        CookieSite::Pinterest => {
            has_active_cookie_value(site, content, now, "_auth", "1")
                && has_active_cookie(site, content, now, "_pinterest_sess")
        }
        CookieSite::YouTube | CookieSite::Reddit => content.lines().any(|line| {
            let line = line.strip_prefix("#HttpOnly_").unwrap_or(line);
            if line.starts_with('#') {
                return false;
            }
            let fields: Vec<_> = line.split('\t').collect();
            fields.len() == 7
                && site.accepts_domain(fields[0])
                && site.accepts_cookie(fields[5])
                && !fields[6].is_empty()
                && fields[4]
                    .parse::<u64>()
                    .is_ok_and(|expiration| expiration == 0 || expiration > now)
        }),
    }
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

    #[test]
    fn domestic_sites_validate_domains_and_required_session_cookies() {
        let header = "# Netscape HTTP Cookie File\n";

        let bili = CookieSite::from_request_kind("bilibiliCookies").unwrap();
        assert_eq!(
            CookieSite::from_url("https://www.bilibili.com/video/BV1xx411c7mD"),
            Some(bili)
        );
        assert_eq!(CookieSite::from_url("https://b23.tv/abc123"), Some(bili));
        assert_eq!(
            CookieSite::from_url("https://bilibili.com.evil.example/video/1"),
            None
        );
        assert!(cookie_text_is_usable(
            bili,
            &format!("{header}#HttpOnly_.bilibili.com\tTRUE\t/\tTRUE\t200\tSESSDATA\tval\n"),
            100
        ));
        assert!(!cookie_text_is_usable(
            bili,
            &format!("{header}.bilibili.com\tTRUE\t/\tTRUE\t200\tbuvid3\tval\n"),
            100
        ));

        let douyin = CookieSite::from_request_kind("douyinCookies").unwrap();
        assert_eq!(
            CookieSite::from_url("https://www.douyin.com/video/712345"),
            Some(douyin)
        );
        assert_eq!(
            CookieSite::from_url("https://www.iesdouyin.com/share/video/712345"),
            Some(douyin)
        );
        assert_eq!(
            CookieSite::from_url("https://douyin.com.evil.example/video/1"),
            None
        );
        assert!(cookie_text_is_usable(
            douyin,
            &format!("{header}#HttpOnly_.douyin.com\tTRUE\t/\tTRUE\t200\tsessionid\tval\n"),
            100
        ));
        assert!(!cookie_text_is_usable(
            douyin,
            &format!("{header}.douyin.com\tTRUE\t/\tTRUE\t200\tmsToken\tval\n"),
            100
        ));

        let xhs = CookieSite::from_request_kind("xiaohongshuCookies").unwrap();
        assert_eq!(
            CookieSite::from_url("https://www.xiaohongshu.com/explore/6612345"),
            Some(xhs)
        );
        assert_eq!(CookieSite::from_url("https://xhslink.com/abc"), Some(xhs));
        assert_eq!(
            CookieSite::from_url("https://xiaohongshu.com.evil.example/explore/1"),
            None
        );
        assert!(cookie_text_is_usable(
            xhs,
            &format!("{header}#HttpOnly_.xiaohongshu.com\tTRUE\t/\tTRUE\t200\tweb_session\tval\n"),
            100
        ));
        assert!(!cookie_text_is_usable(
            xhs,
            &format!("{header}.xiaohongshu.com\tTRUE\t/\tTRUE\t200\ta1\tval\n"),
            100
        ));
    }

    #[test]
    fn extended_social_sites_validate_domains_and_required_session_cookies() {
        let header = "# Netscape HTTP Cookie File\n";

        let threads = CookieSite::from_request_kind("threadsCookies").unwrap();
        assert_eq!(
            CookieSite::from_url("https://www.threads.net/@user/post/abc"),
            Some(threads)
        );
        assert_eq!(
            CookieSite::from_url("https://www.threads.com/@user/post/abc"),
            Some(threads)
        );
        assert_eq!(
            CookieSite::from_url("https://threads.net.evil.example/post/1"),
            None
        );
        assert!(cookie_text_is_usable(
            threads,
            &format!("{header}#HttpOnly_.threads.net\tTRUE\t/\tTRUE\t200\tsessionid\tval\n"),
            100
        ));
        assert!(!cookie_text_is_usable(
            threads,
            &format!("{header}.threads.net\tTRUE\t/\tTRUE\t200\tcsrftoken\tval\n"),
            100
        ));

        let weibo = CookieSite::from_request_kind("weiboCookies").unwrap();
        assert_eq!(
            CookieSite::from_url("https://weibo.com/123456/AbCdEf"),
            Some(weibo)
        );
        assert_eq!(
            CookieSite::from_url("https://m.weibo.cn/detail/123456"),
            Some(weibo)
        );
        assert_eq!(
            CookieSite::from_url("https://weibo.com.evil.example/1"),
            None
        );
        assert!(cookie_text_is_usable(
            weibo,
            &format!("{header}#HttpOnly_.weibo.com\tTRUE\t/\tTRUE\t200\tSUB\tsub_val\n"),
            100
        ));
        assert!(!cookie_text_is_usable(
            weibo,
            &format!("{header}.weibo.com\tTRUE\t/\tTRUE\t200\tSUBP\tsubp_val\n"),
            100
        ));

        let tiktok = CookieSite::from_request_kind("tiktokCookies").unwrap();
        assert_eq!(
            CookieSite::from_url("https://www.tiktok.com/@user/video/123"),
            Some(tiktok)
        );
        assert_eq!(
            CookieSite::from_url("https://tiktok.com.evil.example/video/1"),
            None
        );
        assert!(cookie_text_is_usable(
            tiktok,
            &format!("{header}#HttpOnly_.tiktok.com\tTRUE\t/\tTRUE\t200\tsessionid\tval\n"),
            100
        ));
        assert!(!cookie_text_is_usable(
            tiktok,
            &format!("{header}.tiktok.com\tTRUE\t/\tTRUE\t200\tttwid\tval\n"),
            100
        ));

        let kuaishou = CookieSite::from_request_kind("kuaishouCookies").unwrap();
        assert_eq!(
            CookieSite::from_url("https://www.kuaishou.com/short-video/abc"),
            Some(kuaishou)
        );
        assert_eq!(
            CookieSite::from_url("https://v.kuaishou.com/abc"),
            Some(kuaishou)
        );
        assert_eq!(
            CookieSite::from_url("https://kuaishou.com.evil.example/abc"),
            None
        );
        assert!(cookie_text_is_usable(
            kuaishou,
            &format!(
                "{header}#HttpOnly_.kuaishou.com\tTRUE\t/\tTRUE\t200\tkuaishou.server.web_st\tval\n"
            ),
            100
        ));
        assert!(!cookie_text_is_usable(
            kuaishou,
            &format!("{header}.kuaishou.com\tTRUE\t/\tTRUE\t200\tdid\tval\n"),
            100
        ));

        let pinterest = CookieSite::from_request_kind("pinterestCookies").unwrap();
        assert_eq!(
            CookieSite::from_url("https://www.pinterest.com/pin/123456/"),
            Some(pinterest)
        );
        assert_eq!(
            CookieSite::from_url("https://pin.it/abc123"),
            Some(pinterest)
        );
        assert_eq!(
            CookieSite::from_url("https://pinterest.com.evil.example/pin/1"),
            None
        );
        assert!(cookie_text_is_usable(
            pinterest,
            &format!(
                "{header}.pinterest.com\tTRUE\t/\tTRUE\t200\t_auth\t1\n#HttpOnly_.pinterest.com\tTRUE\t/\tTRUE\t200\t_pinterest_sess\tsess\n"
            ),
            100
        ));
        assert!(!cookie_text_is_usable(
            pinterest,
            &format!(
                "{header}.pinterest.com\tTRUE\t/\tTRUE\t200\t_auth\t0\n#HttpOnly_.pinterest.com\tTRUE\t/\tTRUE\t200\t_pinterest_sess\tsess\n"
            ),
            100
        ));
    }
}
