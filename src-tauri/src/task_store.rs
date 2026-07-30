use crate::downloader::{DownloadTask, TaskStatus, TaskType};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(crate) fn task_history_path() -> PathBuf {
    crate::config::AppConfig::config_path().with_file_name("tasks.json")
}

pub(crate) fn persist_tasks_to_path(
    path: &Path,
    tasks: &HashMap<String, DownloadTask>,
) -> Result<(), String> {
    let content = serde_json::to_vec_pretty(tasks)
        .map_err(|error| format!("Failed to serialize task history: {error}"))?;
    crate::atomic_file::write(path, &content)
        .map_err(|error| format!("Failed to save task history: {error}"))
}

pub(crate) fn load_tasks_from_path(path: &Path) -> HashMap<String, DownloadTask> {
    let Ok(content) = std::fs::read(path) else {
        return HashMap::new();
    };
    let Ok(mut tasks) = serde_json::from_slice::<HashMap<String, DownloadTask>>(&content) else {
        return HashMap::new();
    };

    for task in tasks.values_mut() {
        if task.created_at == 0 {
            task.created_at = task
                .filepath
                .as_deref()
                .and_then(file_modified_millis)
                .unwrap_or_default();
        }
        if matches!(task.status, TaskStatus::Pending | TaskStatus::Downloading) {
            task.status = if task.task_type != TaskType::Video {
                TaskStatus::Paused
            } else {
                TaskStatus::Cancelled
            };
            task.speed.clear();
            task.eta.clear();
        }
    }
    tasks
}

fn file_modified_millis(path: &str) -> Option<u64> {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis()
        .try_into()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_legacy_completed_task_from_download_timestamp() {
        let directory =
            std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let media_path = directory.join("video.mp4");
        std::fs::write(&media_path, b"media").unwrap();
        let history_path = directory.join("tasks.json");
        let history = serde_json::json!({
            "legacy": {
                "id": "legacy",
                "url": "https://example.com/video",
                "title": "Video",
                "format_id": "best",
                "is_playlist": false,
                "status": "Completed",
                "progress": 100.0,
                "speed": "",
                "eta": "",
                "error": null,
                "thumbnail": null,
                "filepath": media_path,
                "browser": null
            }
        });
        std::fs::write(&history_path, serde_json::to_vec(&history).unwrap()).unwrap();

        let tasks = load_tasks_from_path(&history_path);

        assert!(tasks["legacy"].created_at > 0);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn restores_interrupted_direct_file_as_paused() {
        let directory =
            std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let history_path = directory.join("tasks.json");
        let history = serde_json::json!({
            "file": {
                "id": "file",
                "created_at": 1,
                "url": "https://example.com/archive.zip",
                "task_type": "File",
                "title": "archive.zip",
                "format_id": "direct",
                "is_playlist": false,
                "status": "Downloading",
                "progress": 50.0,
                "speed": "1 MB/s",
                "eta": "10s",
                "error": null,
                "thumbnail": null,
                "filepath": "C:\\Downloads\\archive.zip",
                "browser": null,
                "downloaded_bytes": 512,
                "total_bytes": 1024,
                "temp_filepath": "C:\\Downloads\\archive.zip.superdownloader.part"
            }
        });
        std::fs::write(&history_path, serde_json::to_vec(&history).unwrap()).unwrap();

        let tasks = load_tasks_from_path(&history_path);

        assert_eq!(tasks["file"].status, TaskStatus::Paused);
        assert!(tasks["file"].speed.is_empty());
        assert_eq!(tasks["file"].downloaded_bytes, 512);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
