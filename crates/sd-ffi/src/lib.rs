use async_trait::async_trait;
use sd_core::bridge::PlatformBridge;
use sd_core::core::{DownloadProgressEvent, ProgressSink, SuperDownloaderCore};
use sd_core::error::CoreError;
use sd_core::model::{MediaCollection, MediaItem, MediaKind, MediaStream, SubtitleTrack};
use sd_core::proxy::{builtin_cn_direct_preset, ProxyAction, ProxyRule};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FfiError {
    #[error("{reason}")]
    InvalidUrl { reason: String },
    #[error("{reason}")]
    Unsupported { reason: String },
    #[error("{reason}")]
    AuthRequired { reason: String },
    #[error("{reason}")]
    Network { reason: String },
    #[error("{reason}")]
    Parse { reason: String },
    #[error("{reason}")]
    Io { reason: String },
    #[error("Operation cancelled")]
    Cancelled,
}

impl From<CoreError> for FfiError {
    fn from(value: CoreError) -> Self {
        match value {
            CoreError::InvalidUrl(reason) => Self::InvalidUrl { reason },
            CoreError::Unsupported(reason) => Self::Unsupported { reason },
            CoreError::AuthRequired(reason) => Self::AuthRequired { reason },
            CoreError::Network(reason) => Self::Network { reason },
            CoreError::Parse(reason) => Self::Parse { reason },
            CoreError::Io(reason) => Self::Io { reason },
            CoreError::Cancelled => Self::Cancelled,
        }
    }
}

impl From<FfiError> for CoreError {
    fn from(value: FfiError) -> Self {
        match value {
            FfiError::InvalidUrl { reason } => Self::InvalidUrl(reason),
            FfiError::Unsupported { reason } => Self::Unsupported(reason),
            FfiError::AuthRequired { reason } => Self::AuthRequired(reason),
            FfiError::Network { reason } => Self::Network(reason),
            FfiError::Parse { reason } => Self::Parse(reason),
            FfiError::Io { reason } => Self::Io(reason),
            FfiError::Cancelled => Self::Cancelled,
        }
    }
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum FfiMediaKind {
    Video,
    Image,
    LivePhoto,
    Audio,
}

impl From<MediaKind> for FfiMediaKind {
    fn from(value: MediaKind) -> Self {
        match value {
            MediaKind::Video => Self::Video,
            MediaKind::Image => Self::Image,
            MediaKind::LivePhoto => Self::LivePhoto,
            MediaKind::Audio => Self::Audio,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiSubtitleTrack {
    pub lang: String,
    pub label: Option<String>,
    pub url: String,
    pub ext: String,
}

impl From<SubtitleTrack> for FfiSubtitleTrack {
    fn from(value: SubtitleTrack) -> Self {
        Self {
            lang: value.lang,
            label: value.label,
            url: value.url,
            ext: value.ext,
        }
    }
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum FfiProxyAction {
    Direct,
    Global,
    Custom,
}

impl From<FfiProxyAction> for ProxyAction {
    fn from(value: FfiProxyAction) -> Self {
        match value {
            FfiProxyAction::Direct => Self::Direct,
            FfiProxyAction::Global => Self::Global,
            FfiProxyAction::Custom => Self::Custom,
        }
    }
}

impl From<ProxyAction> for FfiProxyAction {
    fn from(value: ProxyAction) -> Self {
        match value {
            ProxyAction::Direct => Self::Direct,
            ProxyAction::Global => Self::Global,
            ProxyAction::Custom => Self::Custom,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiProxyRule {
    pub pattern: String,
    pub action: FfiProxyAction,
    pub custom_proxy: String,
    pub enabled: bool,
}

impl From<FfiProxyRule> for ProxyRule {
    fn from(value: FfiProxyRule) -> Self {
        Self {
            pattern: value.pattern,
            action: value.action.into(),
            custom_proxy: value.custom_proxy,
            enabled: value.enabled,
        }
    }
}

impl From<ProxyRule> for FfiProxyRule {
    fn from(value: ProxyRule) -> Self {
        Self {
            pattern: value.pattern,
            action: value.action.into(),
            custom_proxy: value.custom_proxy,
            enabled: value.enabled,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiMediaStream {
    pub id: String,
    pub url: String,
    pub audio_url: Option<String>,
    pub ext: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub filesize: Option<u64>,
    pub duration: Option<f64>,
    pub bitrate: Option<f64>,
    pub label: Option<String>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    pub is_hls: bool,
    pub http_headers: HashMap<String, String>,
}

impl From<MediaStream> for FfiMediaStream {
    fn from(value: MediaStream) -> Self {
        Self {
            id: value.id,
            url: value.url,
            audio_url: value.audio_url,
            ext: value.ext,
            width: value.width,
            height: value.height,
            fps: value.fps,
            filesize: value.filesize,
            duration: value.duration,
            bitrate: value.bitrate,
            label: value.label,
            vcodec: value.vcodec,
            acodec: value.acodec,
            is_hls: value.is_hls,
            http_headers: value.http_headers,
        }
    }
}

impl From<FfiMediaStream> for MediaStream {
    fn from(value: FfiMediaStream) -> Self {
        Self {
            id: value.id,
            url: value.url,
            audio_url: value.audio_url,
            ext: value.ext,
            width: value.width,
            height: value.height,
            fps: value.fps,
            filesize: value.filesize,
            duration: value.duration,
            bitrate: value.bitrate,
            label: value.label,
            vcodec: value.vcodec,
            acodec: value.acodec,
            is_hls: value.is_hls,
            http_headers: value.http_headers,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiMediaItem {
    pub index: u32,
    pub kind: FfiMediaKind,
    pub thumbnail: Option<String>,
    pub live_photo_video_url: Option<String>,
    pub streams: Vec<FfiMediaStream>,
}

impl From<MediaItem> for FfiMediaItem {
    fn from(value: MediaItem) -> Self {
        Self {
            index: value.index,
            kind: value.kind.into(),
            thumbnail: value.thumbnail,
            live_photo_video_url: value.live_photo_video_url,
            streams: value.streams.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiMediaCollection {
    pub id: String,
    pub platform: String,
    pub title: String,
    pub author: Option<String>,
    pub webpage_url: String,
    pub thumbnail: Option<String>,
    pub current_index: Option<u32>,
    pub items: Vec<FfiMediaItem>,
    pub description: Option<String>,
    pub published_at: Option<String>,
    pub author_url: Option<String>,
    pub subtitles: Vec<FfiSubtitleTrack>,
}

impl From<MediaCollection> for FfiMediaCollection {
    fn from(value: MediaCollection) -> Self {
        Self {
            id: value.id,
            platform: value.platform,
            title: value.title,
            author: value.author,
            webpage_url: value.webpage_url,
            thumbnail: value.thumbnail,
            current_index: value.current_index,
            items: value.items.into_iter().map(Into::into).collect(),
            description: value.description,
            published_at: value.published_at,
            author_url: value.author_url,
            subtitles: value.subtitles.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiDownloadProgress {
    pub task_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub bytes_per_second: f64,
}

#[uniffi::export(with_foreign)]
#[async_trait]
pub trait FfiPlatformBridge: Send + Sync {
    async fn get_cookies(&self, url: String) -> Option<String>;
    async fn fetch_via_webview(&self, url: String, script: String) -> Result<String, FfiError>;
    async fn mux_video_audio(
        &self,
        video_path: String,
        audio_path: String,
        output_path: String,
    ) -> Result<(), FfiError>;
}

#[uniffi::export(with_foreign)]
pub trait FfiProgressListener: Send + Sync {
    fn on_progress(&self, progress: FfiDownloadProgress);
}

struct BridgeAdapter(Arc<dyn FfiPlatformBridge>);

#[async_trait]
impl PlatformBridge for BridgeAdapter {
    async fn get_cookies(&self, url: String) -> Option<String> {
        self.0.get_cookies(url).await
    }

    async fn fetch_via_webview(&self, url: String, script: String) -> Result<String, CoreError> {
        self.0
            .fetch_via_webview(url, script)
            .await
            .map_err(Into::into)
    }

    async fn mux_video_audio(
        &self,
        video_path: String,
        audio_path: String,
        output_path: String,
    ) -> Result<(), CoreError> {
        self.0
            .mux_video_audio(video_path, audio_path, output_path)
            .await
            .map_err(Into::into)
    }
}

struct ProgressAdapter(Arc<dyn FfiProgressListener>);

impl ProgressSink for ProgressAdapter {
    fn on_progress(&self, event: DownloadProgressEvent) {
        self.0.on_progress(FfiDownloadProgress {
            task_id: event.task_id,
            downloaded_bytes: event.downloaded_bytes,
            total_bytes: event.total_bytes,
            bytes_per_second: event.bytes_per_second,
        });
    }
}

#[derive(uniffi::Object)]
pub struct SdClient {
    inner: Arc<SuperDownloaderCore>,
}

#[uniffi::export(async_runtime = "tokio")]
impl SdClient {
    #[uniffi::constructor]
    pub fn new(bridge: Arc<dyn FfiPlatformBridge>) -> Arc<Self> {
        Arc::new(Self {
            inner: Arc::new(SuperDownloaderCore::new(Arc::new(BridgeAdapter(bridge)))),
        })
    }

    pub async fn set_proxy(&self, proxy: String) {
        self.inner.set_proxy(proxy).await;
    }

    pub async fn get_proxy(&self) -> String {
        self.inner.get_proxy().await
    }

    pub async fn set_proxy_rules(&self, rules: Vec<FfiProxyRule>) {
        self.inner
            .set_proxy_rules(rules.into_iter().map(Into::into).collect())
            .await;
    }

    pub async fn get_proxy_rules(&self) -> Vec<FfiProxyRule> {
        self.inner
            .get_proxy_rules()
            .await
            .into_iter()
            .map(Into::into)
            .collect()
    }

    pub fn builtin_cn_direct_rules(&self) -> Vec<FfiProxyRule> {
        builtin_cn_direct_preset()
            .into_iter()
            .map(Into::into)
            .collect()
    }

    pub fn supported_platforms(&self) -> Vec<String> {
        self.inner.supported_platforms()
    }

    pub async fn set_max_connections(&self, max_connections: u64) {
        self.inner.set_max_connections(max_connections).await;
    }

    pub fn is_supported_url(&self, url: String) -> bool {
        self.inner.is_supported_url(&url)
    }

    pub async fn parse_url(&self, url: String) -> Result<FfiMediaCollection, FfiError> {
        self.inner
            .parse_url(&url)
            .await
            .map(Into::into)
            .map_err(Into::into)
    }

    pub async fn download_stream(
        &self,
        task_id: String,
        stream: FfiMediaStream,
        output_path: String,
        listener: Option<Arc<dyn FfiProgressListener>>,
    ) -> Result<String, FfiError> {
        let sink: Option<Arc<dyn ProgressSink>> =
            listener.map(|l| Arc::new(ProgressAdapter(l)) as Arc<dyn ProgressSink>);
        let core_stream: MediaStream = stream.into();
        let saved = self
            .inner
            .download_stream(&task_id, &core_stream, Path::new(&output_path), sink)
            .await?;
        Ok(saved.to_string_lossy().to_string())
    }

    pub async fn download_stream_resumable(
        &self,
        task_id: String,
        stream: FfiMediaStream,
        output_path: String,
        listener: Option<Arc<dyn FfiProgressListener>>,
    ) -> Result<String, FfiError> {
        let sink: Option<Arc<dyn ProgressSink>> =
            listener.map(|l| Arc::new(ProgressAdapter(l)) as Arc<dyn ProgressSink>);
        let core_stream: MediaStream = stream.into();
        let saved = self
            .inner
            .download_stream_resumable(&task_id, &core_stream, Path::new(&output_path), sink)
            .await?;
        Ok(saved.to_string_lossy().to_string())
    }

    pub async fn download_audio_only(
        &self,
        task_id: String,
        stream: FfiMediaStream,
        output_path: String,
        listener: Option<Arc<dyn FfiProgressListener>>,
    ) -> Result<String, FfiError> {
        let sink: Option<Arc<dyn ProgressSink>> =
            listener.map(|l| Arc::new(ProgressAdapter(l)) as Arc<dyn ProgressSink>);
        let core_stream: MediaStream = stream.into();
        let saved = self
            .inner
            .download_audio_only(&task_id, &core_stream, Path::new(&output_path), sink)
            .await?;
        Ok(saved.to_string_lossy().to_string())
    }

    pub async fn clear_partial_download(&self, output_path: String) {
        self.inner
            .clear_partial_download(Path::new(&output_path))
            .await;
    }

    pub async fn cancel_task(&self, task_id: String) -> bool {
        self.inner.cancel_task(&task_id).await
    }
}
