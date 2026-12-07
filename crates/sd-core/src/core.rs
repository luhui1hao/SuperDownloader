use crate::bridge::PlatformBridge;
use crate::error::CoreError;
use crate::extractor::{ExtractContext, ExtractorRegistry};
use crate::model::{MediaCollection, MediaStream};
use crate::transfer::direct::{self, TransferError};
use crate::transfer::hls;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::{watch, Mutex, RwLock};

#[derive(Debug, Clone)]
pub struct DownloadProgressEvent {
    pub task_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub bytes_per_second: f64,
}

pub trait ProgressSink: Send + Sync {
    fn on_progress(&self, event: DownloadProgressEvent);
}

pub struct SuperDownloaderCore {
    bridge: Arc<dyn PlatformBridge>,
    registry: ExtractorRegistry,
    proxy: RwLock<String>,
    max_connections: RwLock<u64>,
    cancel_senders: Mutex<HashMap<String, watch::Sender<bool>>>,
}

impl SuperDownloaderCore {
    pub fn new(bridge: Arc<dyn PlatformBridge>) -> Self {
        Self {
            bridge,
            registry: ExtractorRegistry::new(),
            proxy: RwLock::new(String::new()),
            max_connections: RwLock::new(4),
            cancel_senders: Mutex::new(HashMap::new()),
        }
    }

    pub async fn set_proxy(&self, proxy: String) {
        *self.proxy.write().await = proxy;
    }

    pub async fn get_proxy(&self) -> String {
        self.proxy.read().await.clone()
    }

    pub async fn set_max_connections(&self, max_connections: u64) {
        *self.max_connections.write().await = max_connections.clamp(1, 16);
    }

    pub fn is_supported_url(&self, url: &str) -> bool {
        let Some(extracted) = extract_first_url(url) else {
            return false;
        };
        self.registry.supports(&extracted)
    }

    pub async fn parse_url(&self, url: &str) -> Result<MediaCollection, CoreError> {
        let extracted = extract_first_url(url).ok_or_else(|| {
            CoreError::InvalidUrl("输入内容中未找到有效的 http/https 链接".to_string())
        })?;
        let proxy = self.proxy.read().await.clone();
        let ctx = ExtractContext::with_bridge(self.bridge.clone(), proxy);
        self.registry.extract(&extracted, &ctx).await
    }

    pub async fn cancel_task(&self, task_id: &str) -> bool {
        let senders = self.cancel_senders.lock().await;
        if let Some(sender) = senders.get(task_id) {
            let _ = sender.send(true);
            return true;
        }
        false
    }

    /// Downloads a resolved `MediaStream` to `output_path`.
    ///
    /// Automatically chooses:
    /// - Concurrent HLS segment download when `stream.is_hls` is true
    /// - Dual-stream download + native lossless mux via `PlatformBridge::mux_video_audio` when
    ///   `stream.audio_url` is present
    /// - Multi-connection direct HTTP download otherwise
    pub async fn download_stream(
        &self,
        task_id: &str,
        stream: &MediaStream,
        output_path: &Path,
        progress: Option<Arc<dyn ProgressSink>>,
    ) -> Result<PathBuf, CoreError> {
        let proxy = self.proxy.read().await.clone();
        let max_connections = *self.max_connections.read().await;

        let (tx, mut rx) = watch::channel(false);
        {
            let mut senders = self.cancel_senders.lock().await;
            senders.insert(task_id.to_string(), tx);
        }

        let mut headers = stream.http_headers.clone();
        if !headers.keys().any(|k| k.eq_ignore_ascii_case("cookie")) {
            if let Some(cookie) = self.bridge.get_cookies(stream.url.clone()).await {
                if !cookie.trim().is_empty() {
                    headers.insert("Cookie".to_string(), cookie);
                }
            }
        }

        let result = if stream.is_hls {
            self.download_hls_stream(
                task_id,
                &stream.url,
                &proxy,
                &headers,
                output_path,
                max_connections,
                &mut rx,
                progress,
            )
            .await
        } else if let Some(audio_url) = stream.audio_url.as_deref() {
            self.download_and_mux_streams(
                task_id,
                &stream.url,
                audio_url,
                &proxy,
                &headers,
                output_path,
                max_connections,
                &mut rx,
                progress,
            )
            .await
        } else {
            self.download_single_stream(
                task_id,
                &stream.url,
                &proxy,
                &headers,
                output_path,
                max_connections,
                &mut rx,
                progress,
            )
            .await
        };

        {
            let mut senders = self.cancel_senders.lock().await;
            senders.remove(task_id);
        }

        result.map(|()| output_path.to_path_buf())
    }

    #[allow(clippy::too_many_arguments)]
    async fn download_single_stream(
        &self,
        task_id: &str,
        url: &str,
        proxy: &str,
        headers: &HashMap<String, String>,
        output_path: &Path,
        max_connections: u64,
        cancelled: &mut watch::Receiver<bool>,
        progress: Option<Arc<dyn ProgressSink>>,
    ) -> Result<(), CoreError> {
        if let Some(parent) = output_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| CoreError::Io(format!("Failed to create output directory: {e}")))?;
        }
        let part_path = sibling_temp_path(output_path, "part");
        let task_id_owned = task_id.to_string();

        let outcome = direct::download_with_headers(
            url,
            proxy,
            headers,
            &part_path,
            None,
            max_connections,
            0,
            cancelled,
            |p| {
                let sink = progress.clone();
                let id = task_id_owned.clone();
                async move {
                    if let Some(sink) = sink {
                        sink.on_progress(DownloadProgressEvent {
                            task_id: id,
                            downloaded_bytes: p.downloaded,
                            total_bytes: p.total,
                            bytes_per_second: p.bytes_per_second,
                        });
                    }
                    Ok(())
                }
            },
        )
        .await;

        match outcome {
            Ok(()) => crate::atomic_file::replace(&part_path, output_path)
                .map_err(|e| CoreError::Io(format!("Failed to finalize download file: {e}"))),
            Err(TransferError::Interrupted) => {
                let _ = tokio::fs::remove_file(&part_path).await;
                Err(CoreError::Cancelled)
            }
            Err(TransferError::Failed(msg)) => {
                let _ = tokio::fs::remove_file(&part_path).await;
                Err(CoreError::Network(msg))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn download_hls_stream(
        &self,
        task_id: &str,
        url: &str,
        proxy: &str,
        headers: &HashMap<String, String>,
        output_path: &Path,
        max_connections: u64,
        cancelled: &mut watch::Receiver<bool>,
        progress: Option<Arc<dyn ProgressSink>>,
    ) -> Result<(), CoreError> {
        let part_path = sibling_temp_path(output_path, "hls.part");
        let task_id_owned = task_id.to_string();

        let outcome = hls::download_hls(
            url,
            proxy,
            headers,
            &part_path,
            max_connections,
            cancelled,
            |p| {
                let sink = progress.clone();
                let id = task_id_owned.clone();
                async move {
                    if let Some(sink) = sink {
                        // Estimate total bytes proportionally from segment ratio for smooth progress bars.
                        let estimated_total = if p.completed_segments > 0 {
                            (p.downloaded_bytes * p.total_segments) / p.completed_segments
                        } else {
                            0
                        };
                        sink.on_progress(DownloadProgressEvent {
                            task_id: id,
                            downloaded_bytes: p.downloaded_bytes,
                            total_bytes: estimated_total,
                            bytes_per_second: p.bytes_per_second,
                        });
                    }
                    Ok(())
                }
            },
        )
        .await;

        match outcome {
            Ok(()) => crate::atomic_file::replace(&part_path, output_path)
                .map_err(|e| CoreError::Io(format!("Failed to finalize HLS output: {e}"))),
            Err(TransferError::Interrupted) => {
                let _ = tokio::fs::remove_file(&part_path).await;
                Err(CoreError::Cancelled)
            }
            Err(TransferError::Failed(msg)) => {
                let _ = tokio::fs::remove_file(&part_path).await;
                Err(CoreError::Network(msg))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn download_and_mux_streams(
        &self,
        task_id: &str,
        video_url: &str,
        audio_url: &str,
        proxy: &str,
        headers: &HashMap<String, String>,
        output_path: &Path,
        max_connections: u64,
        cancelled: &mut watch::Receiver<bool>,
        progress: Option<Arc<dyn ProgressSink>>,
    ) -> Result<(), CoreError> {
        let video_temp = sibling_temp_path(output_path, "video.mp4");
        let audio_temp = sibling_temp_path(output_path, "audio.m4a");

        let video_res = self
            .download_single_stream(
                task_id,
                video_url,
                proxy,
                headers,
                &video_temp,
                max_connections,
                cancelled,
                progress,
            )
            .await;
        if let Err(err) = video_res {
            let _ = tokio::fs::remove_file(&video_temp).await;
            return Err(err);
        }

        let audio_res = self
            .download_single_stream(
                task_id,
                audio_url,
                proxy,
                headers,
                &audio_temp,
                max_connections.min(2),
                cancelled,
                None,
            )
            .await;
        if let Err(err) = audio_res {
            let _ = tokio::fs::remove_file(&video_temp).await;
            let _ = tokio::fs::remove_file(&audio_temp).await;
            return Err(err);
        }

        let mux_res = self
            .bridge
            .mux_video_audio(
                video_temp.to_string_lossy().to_string(),
                audio_temp.to_string_lossy().to_string(),
                output_path.to_string_lossy().to_string(),
            )
            .await;

        let _ = tokio::fs::remove_file(&video_temp).await;
        let _ = tokio::fs::remove_file(&audio_temp).await;
        mux_res
    }
}

fn sibling_temp_path(target: &Path, suffix: &str) -> PathBuf {
    let filename = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("download");
    target.with_file_name(format!(".{filename}.{}.{suffix}", uuid::Uuid::new_v4()))
}

/// Extracts the first valid `http://` or `https://` URL from raw user input or mobile share text
/// (e.g., Douyin / Xiaohongshu copy-paste snippets containing captions and hashtags).
pub fn extract_first_url(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut search_start = 0;
    while search_start < trimmed.len() {
        let rest = &trimmed[search_start..];
        let next_https = rest.find("https://");
        let next_http = rest.find("http://");
        let rel_pos = match (next_https, next_http) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => return None,
        };
        let url_start = search_start + rel_pos;
        let tail = &trimmed[url_start..];
        let raw_token: String = tail
            .chars()
            .take_while(|c| {
                !c.is_whitespace()
                    && !matches!(
                        c,
                        '"' | '\'' | '<' | '>' | '`' | '，' | '。' | '！' | '？' | '）' | '】' | '》' | '、'
                    )
            })
            .collect();
        let candidate = raw_token.trim_end_matches(['.', ',', ';', ':', ')', ']', '!']);
        if let Ok(parsed) = url::Url::parse(candidate) {
            if matches!(parsed.scheme(), "http" | "https") && parsed.host_str().is_some() {
                return Some(candidate.to_string());
            }
        }
        search_start = url_start + 4;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_url_from_douyin_and_xiaohongshu_share_text() {
        let douyin_share = "2.38 L@j.cA :7pm Pxf:/ 07/14 已经没有什么能让无锡人睁开眼睛的了 除非……# 无锡  https://v.douyin.com/CcpZ989Z6K0/ 复制此链接，打开Dou音搜索，直接观看视频！";
        assert_eq!(
            extract_first_url(douyin_share).as_deref(),
            Some("https://v.douyin.com/CcpZ989Z6K0/")
        );

        let xhs_share = "超好看的分享！ http://xhslink.com/a/abc123，复制本条信息打开小红书";
        assert_eq!(
            extract_first_url(xhs_share).as_deref(),
            Some("http://xhslink.com/a/abc123")
        );

        assert_eq!(extract_first_url("没有链接的纯文本"), None);
    }
}
