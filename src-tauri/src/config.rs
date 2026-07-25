use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub download_path: String,
    pub max_concurrent: u32,
    pub default_format: String,
    pub filename_template: String,
    #[serde(default)]
    pub proxy: String,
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
            default_format: "best".to_string(),
            filename_template: "%(title)s.%(ext)s".to_string(),
            proxy: String::new(),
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
        if self.filename_template.trim().is_empty() {
            return Err("Filename template cannot be empty".to_string());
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
        fs::write(path, content).map_err(|error| format!("Failed to save config: {}", error))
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
}
