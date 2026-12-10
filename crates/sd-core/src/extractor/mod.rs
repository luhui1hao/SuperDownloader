pub mod bilibili;
pub mod direct_media;
pub mod douyin;
pub mod instagram;
pub mod kuaishou;
pub mod pinterest;
pub mod reddit;
pub mod threads;
pub mod tiktok;
pub mod twitter;
pub mod weibo;
pub mod xiaohongshu;
pub mod youtube;
pub mod zhihu;

use crate::bridge::{NoopPlatformBridge, PlatformBridge};
use crate::error::CoreError;
use crate::model::MediaCollection;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

#[derive(Clone)]
pub struct ExtractContext {
    pub proxy: String,
    pub cookie_header: Option<String>,
    pub bridge: Arc<dyn PlatformBridge>,
}

impl Default for ExtractContext {
    fn default() -> Self {
        Self {
            proxy: String::new(),
            cookie_header: None,
            bridge: Arc::new(NoopPlatformBridge),
        }
    }
}

impl ExtractContext {
    pub fn with_bridge(bridge: Arc<dyn PlatformBridge>, proxy: String) -> Self {
        Self {
            proxy,
            cookie_header: None,
            bridge,
        }
    }

    pub async fn resolve_cookies(&self, url: &str) -> Option<String> {
        if let Some(explicit) = self
            .cookie_header
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Some(explicit.to_string());
        }
        self.bridge
            .get_cookies(url.to_string())
            .await
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
    }
}

pub type ExtractFuture<'a> =
    Pin<Box<dyn Future<Output = Result<MediaCollection, CoreError>> + Send + 'a>>;

pub trait SiteExtractor: Send + Sync {
    fn name(&self) -> &'static str;
    fn can_handle(&self, url: &str) -> bool;
    fn extract<'a>(&'a self, url: &'a str, ctx: &'a ExtractContext) -> ExtractFuture<'a>;
}

pub struct ExtractorRegistry {
    extractors: Vec<Box<dyn SiteExtractor>>,
}

impl Default for ExtractorRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ExtractorRegistry {
    pub fn new() -> Self {
        Self {
            extractors: vec![
                Box::new(bilibili::BilibiliExtractor),
                Box::new(youtube::YoutubeExtractor),
                Box::new(twitter::TwitterExtractor),
                Box::new(instagram::InstagramExtractor),
                Box::new(threads::ThreadsExtractor),
                Box::new(xiaohongshu::XiaohongshuExtractor),
                Box::new(douyin::DouyinExtractor),
                Box::new(weibo::WeiboExtractor),
                Box::new(tiktok::TikTokExtractor),
                Box::new(kuaishou::KuaishouExtractor),
                Box::new(pinterest::PinterestExtractor),
                Box::new(reddit::RedditExtractor),
                Box::new(zhihu::ZhihuExtractor),
                Box::new(direct_media::DirectMediaExtractor),
            ],
        }
    }

    pub fn register(&mut self, extractor: Box<dyn SiteExtractor>) {
        self.extractors.push(extractor);
    }

    pub fn supported_names(&self) -> Vec<&'static str> {
        self.extractors.iter().map(|e| e.name()).collect()
    }

    pub fn supports(&self, url: &str) -> bool {
        self.extractors.iter().any(|extractor| extractor.can_handle(url))
    }

    pub async fn extract(
        &self,
        url: &str,
        ctx: &ExtractContext,
    ) -> Result<MediaCollection, CoreError> {
        let extractor = self
            .extractors
            .iter()
            .find(|extractor| extractor.can_handle(url))
            .ok_or_else(|| CoreError::Unsupported(format!("No native extractor for URL: {url}")))?;
        extractor.extract(url, ctx).await
    }
}
