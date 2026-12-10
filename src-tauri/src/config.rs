use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub download_path: String,
    pub max_concurrent: u32,
    #[serde(default = "default_file_download_concurrency")]
    pub file_download_concurrency: u32,
    #[serde(default = "default_video_fragment_concurrency")]
    pub video_fragment_concurrency: u32,
    pub default_format: String,
    pub filename_template: String,
    #[serde(default)]
    pub proxy: String,
    #[serde(default)]
    pub proxy_rules: Vec<sd_core::proxy::ProxyRule>,
    #[serde(default)]
    pub preferred_browser: String,
    #[serde(default = "default_true")]
    pub auto_update_ytdlp: bool,
    #[serde(default)]
    pub speed_limit_kbps: u32,
    #[serde(default)]
    pub organize_mode: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default = "default_true")]
    pub notify_on_complete: bool,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub clipboard_watch: bool,
    #[serde(default = "default_torrent_engine")]
    pub torrent_engine_preference: String,
    #[serde(default)]
    pub max_auto_retries: u32,
    #[serde(default)]
    pub post_queue_action: String,
    #[serde(default)]
    pub schedule_enabled: bool,
    #[serde(default)]
    pub schedule_start_hour: u8,
    #[serde(default = "default_schedule_end_hour")]
    pub schedule_end_hour: u8,
    #[serde(default)]
    pub local_api_enabled: bool,
    #[serde(default = "default_local_api_port")]
    pub local_api_port: u16,
    #[serde(default)]
    pub local_api_token: String,
    #[serde(default)]
    pub webhook_url: String,
}

fn default_schedule_end_hour() -> u8 {
    7
}

fn default_local_api_port() -> u16 {
    17890
}

fn default_true() -> bool {
    true
}

fn default_theme() -> String {
    "system".to_string()
}

fn default_language() -> String {
    "zh-CN".to_string()
}

fn default_torrent_engine() -> String {
    "auto".to_string()
}

fn default_file_download_concurrency() -> u32 {
    4
}

fn default_video_fragment_concurrency() -> u32 {
    1
}

impl Default for AppConfig {
    fn default() -> Self {
        let download_path = dirs::download_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("SuperDownloader")
            .to_string_lossy()
            .to_string();

        Self {
            download_path,
            max_concurrent: 3,
            file_download_concurrency: default_file_download_concurrency(),
            video_fragment_concurrency: default_video_fragment_concurrency(),
            default_format: "best".to_string(),
            filename_template: "%(title)s.%(ext)s".to_string(),
            proxy: String::new(),
            proxy_rules: Vec::new(),
            preferred_browser: String::new(),
            auto_update_ytdlp: true,
            speed_limit_kbps: 0,
            organize_mode: String::new(),
            theme: default_theme(),
            close_to_tray: true,
            notify_on_complete: true,
            language: default_language(),
            clipboard_watch: false,
            torrent_engine_preference: default_torrent_engine(),
            max_auto_retries: 0,
            post_queue_action: String::new(),
            schedule_enabled: false,
            schedule_start_hour: 0,
            schedule_end_hour: default_schedule_end_hour(),
            local_api_enabled: false,
            local_api_port: default_local_api_port(),
            local_api_token: String::new(),
            webhook_url: String::new(),
        }
    }
}

impl AppConfig {
    pub fn resolve_proxy_for_url(&self, url: &str) -> String {
        let routing = sd_core::proxy::ProxyRoutingConfig {
            global_proxy: self.proxy.clone(),
            rules: self.proxy_rules.clone(),
        };
        routing.resolve_for_url(url)
    }
    pub fn config_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("SuperDownloader")
            .join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if path.exists() {
            match fs::read_to_string(&path) {
                Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
                Err(_) => Self::default(),
            }
        } else {
            let config = Self::default();
            let _ = config.save();
            config
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.download_path.trim().is_empty() {
            return Err("Download path cannot be empty".to_string());
        }
        if !(1..=10).contains(&self.max_concurrent) {
            return Err("Maximum concurrent downloads must be between 1 and 10".to_string());
        }
        if !(1..=16).contains(&self.file_download_concurrency) {
            return Err("文件下载并行连接数必须是 1 到 16 之间的整数".to_string());
        }
        if !(1..=32).contains(&self.video_fragment_concurrency) {
            return Err("视频分片并行数必须是 1 到 32 之间的整数".to_string());
        }
        if self.filename_template.trim().is_empty() {
            return Err("Filename template cannot be empty".to_string());
        }
        if !matches!(
            self.preferred_browser.as_str(),
            "" | "chrome" | "edge" | "firefox"
        ) {
            return Err("Unsupported browser selection".to_string());
        }
        if self.speed_limit_kbps > 1_000_000 {
            return Err("下载限速不能超过 1000000 KB/s".to_string());
        }
        if !matches!(
            self.organize_mode.as_str(),
            "" | "none" | "site" | "site_uploader" | "date"
        ) {
            return Err("不支持的自动分类归档规则".to_string());
        }
        if !matches!(self.theme.as_str(), "" | "system" | "light" | "dark") {
            return Err("不支持的主题模式".to_string());
        }
        if !matches!(self.language.as_str(), "" | "zh-CN" | "en-US") {
            return Err("不支持的界面语言".to_string());
        }
        if !matches!(
            self.torrent_engine_preference.as_str(),
            "" | "auto" | "aria2" | "qbittorrent"
        ) {
            return Err("不支持的 BT 引擎选项".to_string());
        }
        if self.max_auto_retries > 5 {
            return Err("失败自动重试次数不能超过 5 次".to_string());
        }
        if !matches!(self.post_queue_action.as_str(), "" | "none" | "sleep" | "shutdown") {
            return Err("不支持的队列完成动作".to_string());
        }
        if self.schedule_start_hour > 23 || self.schedule_end_hour > 23 {
            return Err("定时下载时段小时必须在 0 到 23 之间".to_string());
        }
        if self.local_api_port < 1024 {
            return Err("本地 HTTP API 端口必须大于等于 1024".to_string());
        }
        Ok(())
    }

    pub fn save(&self) -> Result<(), String> {
        self.validate()?;
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Failed to create config directory: {}", error))?;
        }
        let content = serde_json::to_string_pretty(self)
            .map_err(|error| format!("Failed to serialize config: {}", error))?;
        crate::atomic_file::write(&path, content.as_bytes())
            .map_err(|error| format!("Failed to save config: {error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_concurrency_limit() {
        let config = AppConfig {
            max_concurrent: 0,
            ..AppConfig::default()
        };

        assert!(config.validate().is_err());
    }

    #[test]
    fn rejects_empty_download_path() {
        let config = AppConfig {
            download_path: " ".to_string(),
            ..AppConfig::default()
        };

        assert!(config.validate().is_err());
    }

    #[test]
    fn legacy_config_enables_safe_defaults() {
        let config: AppConfig = serde_json::from_value(serde_json::json!({
            "download_path": "C:\\Downloads",
            "max_concurrent": 3,
            "default_format": "best",
            "filename_template": "%(title)s.%(ext)s",
            "proxy": ""
        }))
        .unwrap();

        assert!(config.auto_update_ytdlp);
        assert!(config.preferred_browser.is_empty());
        assert_eq!(config.file_download_concurrency, 4);
        assert_eq!(config.video_fragment_concurrency, 1);
    }

    #[test]
    fn validates_file_download_concurrency() {
        for (value, valid) in [(0, false), (1, true), (4, true), (16, true), (17, false)] {
            let config = AppConfig {
                file_download_concurrency: value,
                ..AppConfig::default()
            };
            assert_eq!(config.validate().is_ok(), valid);
        }
    }

    #[test]
    fn validates_video_fragment_concurrency() {
        for (value, valid) in [(0, false), (1, true), (32, true), (33, false)] {
            let config = AppConfig {
                video_fragment_concurrency: value,
                ..AppConfig::default()
            };
            assert_eq!(config.validate().is_ok(), valid);
        }
    }

    #[test]
    fn rejects_unsupported_browser() {
        let config = AppConfig {
            preferred_browser: "unknown".to_string(),
            ..AppConfig::default()
        };

        assert!(config.validate().is_err());
    }

    #[test]
    fn validates_speed_limit_and_organize_mode() {
        let mut config = AppConfig::default();
        config.speed_limit_kbps = 5120;
        config.organize_mode = "site_uploader".to_string();
        assert!(config.validate().is_ok());

        config.speed_limit_kbps = 1_000_001;
        assert!(config.validate().is_err());

        config.speed_limit_kbps = 0;
        config.organize_mode = "invalid".to_string();
        assert!(config.validate().is_err());

        config.organize_mode = String::new();
        config.theme = "dark".to_string();
        assert!(config.validate().is_ok());

        config.theme = "neon".to_string();
        assert!(config.validate().is_err());

        config.theme = "system".to_string();
        config.language = "en-US".to_string();
        config.torrent_engine_preference = "aria2".to_string();
        assert!(config.validate().is_ok());

        config.language = "fr-FR".to_string();
        assert!(config.validate().is_err());

        config.language = "zh-CN".to_string();
        config.torrent_engine_preference = "transmission".to_string();
        assert!(config.validate().is_err());
    }
}
