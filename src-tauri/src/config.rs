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
    pub preferred_browser: String,
    #[serde(default = "default_true")]
    pub auto_update_ytdlp: bool,
}

fn default_true() -> bool {
    true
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
            preferred_browser: String::new(),
            auto_update_ytdlp: true,
        }
    }
}

impl AppConfig {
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
}
