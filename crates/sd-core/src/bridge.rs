use crate::error::CoreError;
use async_trait::async_trait;

/// Host-platform capabilities provided by iOS (Swift), Android (Kotlin), or Desktop (Tauri).
///
/// Keeping OS-specific interactions behind this trait lets `sd-core` stay 100% pure Rust
/// while delegating WebView cookies, anti-bot fallback rendering, and hardware-accelerated
/// lossless audio/video muxing to native OS frameworks.
#[async_trait]
pub trait PlatformBridge: Send + Sync {
    /// Returns a `Cookie` header string (e.g. `auth_token=...; ct0=...`) for `url` if available.
    async fn get_cookies(&self, url: String) -> Option<String>;

    /// Loads `url` in a native offscreen/headless WebView and returns either the rendered HTML
    /// (when `script` is empty) or the string result of evaluating `script`.
    async fn fetch_via_webview(&self, url: String, script: String) -> Result<String, CoreError>;

    /// Losslessly muxes separate video and audio files (e.g. `AVMutableComposition` on iOS,
    /// `MediaMuxer` on Android) into `output_path`.
    async fn mux_video_audio(
        &self,
        video_path: String,
        audio_path: String,
        output_path: String,
    ) -> Result<(), CoreError>;
}

/// Default no-op bridge used in pure-HTTP contexts and offline unit tests.
#[derive(Debug, Default)]
pub struct NoopPlatformBridge;

#[async_trait]
impl PlatformBridge for NoopPlatformBridge {
    async fn get_cookies(&self, _url: String) -> Option<String> {
        None
    }

    async fn fetch_via_webview(&self, _url: String, _script: String) -> Result<String, CoreError> {
        Err(CoreError::Unsupported(
            "WebView fallback is not available on this platform".to_string(),
        ))
    }

    async fn mux_video_audio(
        &self,
        _video_path: String,
        _audio_path: String,
        _output_path: String,
    ) -> Result<(), CoreError> {
        Err(CoreError::Unsupported(
            "Native media muxing is not available on this platform".to_string(),
        ))
    }
}
