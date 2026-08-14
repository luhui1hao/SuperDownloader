use std::fs;
use std::path::{Path, PathBuf};

pub const COOKIE_FILE_NAME: &str = "youtube-browser-cookies.txt";

pub fn cookie_file_path() -> PathBuf {
    crate::config::AppConfig::config_path().with_file_name(COOKIE_FILE_NAME)
}

pub fn existing_cookie_file_for_url(url: &str) -> Option<PathBuf> {
    if !is_youtube_url(url) {
        return None;
    }

    let path = cookie_file_path();
    let metadata = fs::metadata(&path).ok()?;
    if !metadata.is_file() || metadata.len() < 64 {
        return None;
    }

    let content = fs::read_to_string(&path).ok()?;
    if !content.starts_with("# Netscape HTTP Cookie File") {
        return None;
    }

    Some(path)
}

pub fn write_cookie_file(content: &str) -> std::io::Result<()> {
    crate::atomic_file::write(&cookie_file_path(), content.as_bytes())
}

fn is_youtube_url(url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    matches!(
        parsed.host_str(),
        Some("youtube.com" | "www.youtube.com" | "m.youtube.com")
    )
}

#[allow(dead_code)]
fn is_cookie_file(path: &Path) -> bool {
    fs::metadata(path)
        .map(|metadata| metadata.is_file())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_youtube_urls_use_the_bridge() {
        assert!(is_youtube_url("https://www.youtube.com/shorts/example"));
        assert!(is_youtube_url("https://m.youtube.com/watch?v=example"));
        assert!(!is_youtube_url("https://www.google.com/"));
    }
}
