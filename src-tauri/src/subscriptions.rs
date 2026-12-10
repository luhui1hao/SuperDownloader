use crate::downloader::MediaDownloadOptions;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_SEEN_IDS: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    pub id: String,
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub thumbnail: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_check_interval")]
    pub check_interval_minutes: u32,
    #[serde(default = "default_format")]
    pub format_id: String,
    #[serde(default)]
    pub options: MediaDownloadOptions,
    #[serde(default)]
    pub seen_ids: Vec<String>,
    #[serde(default)]
    pub last_checked_at: Option<u64>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub total_downloaded: u32,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub is_live_monitor: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscriptionCheckResult {
    pub subscription_id: String,
    pub title: String,
    pub new_items_queued: usize,
    pub error: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_check_interval() -> u32 {
    60
}

fn default_format() -> String {
    "best".to_string()
}

pub fn subscriptions_path() -> PathBuf {
    crate::config::AppConfig::config_path().with_file_name("subscriptions.json")
}

pub fn load_subscriptions_from_path(path: &Path) -> Vec<Subscription> {
    if !path.exists() {
        return Vec::new();
    }
    match fs::read_to_string(path) {
        Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

pub fn persist_subscriptions_to_path(
    path: &Path,
    subscriptions: &[Subscription],
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Failed to create subscriptions directory: {error}"))?;
    }
    let content = serde_json::to_string_pretty(subscriptions)
        .map_err(|error| format!("Failed to serialize subscriptions: {error}"))?;
    crate::atomic_file::write(path, content.as_bytes())
        .map_err(|error| format!("Failed to save subscriptions: {error}"))
}

pub fn trim_seen_ids(seen_ids: &mut Vec<String>) {
    if seen_ids.len() > MAX_SEEN_IDS {
        let excess = seen_ids.len() - MAX_SEEN_IDS;
        seen_ids.drain(0..excess);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_and_loads_subscriptions_round_trip() {
        let dir = std::env::temp_dir().join(format!("super-dl-subs-{}", uuid::Uuid::new_v4()));
        let path = dir.join("subscriptions.json");
        let sub = Subscription {
            id: "sub-1".to_string(),
            url: "https://www.youtube.com/@demo/videos".to_string(),
            title: "Demo Channel".to_string(),
            thumbnail: None,
            enabled: true,
            check_interval_minutes: 60,
            format_id: "best".to_string(),
            options: MediaDownloadOptions::default(),
            seen_ids: vec!["https://www.youtube.com/watch?v=1".to_string()],
            last_checked_at: Some(12345),
            last_error: None,
            total_downloaded: 1,
            created_at: 10000,
            is_live_monitor: false,
        };

        persist_subscriptions_to_path(&path, &[sub]).unwrap();
        let loaded = load_subscriptions_from_path(&path);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].title, "Demo Channel");
        assert_eq!(loaded[0].seen_ids.len(), 1);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn caps_seen_ids_to_max_limit() {
        let mut ids: Vec<String> = (0..(MAX_SEEN_IDS + 20))
            .map(|idx| format!("id-{idx}"))
            .collect();
        trim_seen_ids(&mut ids);
        assert_eq!(ids.len(), MAX_SEEN_IDS);
        assert_eq!(ids.first().map(String::as_str), Some("id-20"));
    }
}
