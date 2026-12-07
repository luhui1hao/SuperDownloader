pub mod direct;
pub mod hls;

use crate::error::CoreError;
use crate::proxy::normalize_proxy_url;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::Client;
use std::collections::HashMap;
use std::time::Duration;

pub fn build_http_client(proxy: &str, user_agent: &str) -> Result<Client, CoreError> {
    build_http_client_with_headers(proxy, user_agent, &HashMap::new())
}

pub fn build_no_redirect_http_client(proxy: &str, user_agent: &str) -> Result<Client, CoreError> {
    build_http_client_inner(proxy, user_agent, &HashMap::new(), reqwest::redirect::Policy::none())
}

pub fn build_http_client_with_headers(
    proxy: &str,
    user_agent: &str,
    headers: &HashMap<String, String>,
) -> Result<Client, CoreError> {
    build_http_client_inner(proxy, user_agent, headers, reqwest::redirect::Policy::limited(10))
}

fn build_http_client_inner(
    proxy: &str,
    user_agent: &str,
    headers: &HashMap<String, String>,
    redirect_policy: reqwest::redirect::Policy,
) -> Result<Client, CoreError> {
    let mut default_headers = HeaderMap::new();
    for (name, value) in headers {
        if let (Ok(header_name), Ok(header_value)) = (
            HeaderName::from_bytes(name.trim().as_bytes()),
            HeaderValue::from_str(value.trim()),
        ) {
            default_headers.insert(header_name, header_value);
        }
    }

    let mut builder = Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(90))
        .redirect(redirect_policy)
        .user_agent(user_agent)
        .default_headers(default_headers);

    #[cfg(target_os = "android")]
    {
        let root_store = rustls::RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect(),
        };
        let tls_config = rustls::ClientConfig::builder()
            .with_root_certificates(root_store)
            .with_no_client_auth();
        builder = builder.tls_backend_preconfigured(tls_config);
    }

    let trimmed = proxy.trim();
    if !trimmed.is_empty() {
        let normalized = normalize_proxy_url(trimmed).unwrap_or_else(|| trimmed.to_string());
        builder = builder.proxy(
            reqwest::Proxy::all(&normalized)
                .map_err(|error| CoreError::InvalidUrl(format!("Invalid proxy: {error}")))?,
        );
    }

    builder
        .build()
        .map_err(|error| CoreError::Network(format!("Failed to create HTTP client: {error}")))
}
