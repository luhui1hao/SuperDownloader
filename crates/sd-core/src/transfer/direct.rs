use crate::transfer::build_http_client_with_headers;
use reqwest::header::{
    HeaderValue, ACCEPT_ENCODING, ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_ENCODING,
    CONTENT_RANGE, ETAG, IF_RANGE, RANGE,
};
use reqwest::{Client, Response, StatusCode, Url};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::fs::{File, OpenOptions};
use tokio::io::AsyncWriteExt;
use tokio::sync::{watch, Mutex};
use tokio::task::JoinSet;

const RANGE_SIZE: u64 = 2 * 1024 * 1024;
const MIN_PARALLEL_CHUNKS: u64 = 2;
const MIN_PARALLEL_SIZE: u64 = RANGE_SIZE * MIN_PARALLEL_CHUNKS;

#[derive(Debug)]
pub enum TransferError {
    Interrupted,
    Failed(String),
}

pub struct Progress {
    pub downloaded: u64,
    pub total: u64,
    pub validator: Option<String>,
    pub bytes_per_second: f64,
    pub transfer_lanes: Option<u64>,
    pub suggested_filename: Option<String>,
}

struct PartialFile {
    file: File,
    downloaded: u64,
    total: Option<u64>,
    validator: Option<String>,
    suggested_filename: Option<String>,
    sample: (Instant, u64),
    transfer_lanes: Option<u64>,
}

impl PartialFile {
    async fn append(&mut self, bytes: &[u8]) -> Result<(), TransferError> {
        let end = self.downloaded + bytes.len() as u64;
        if self.total.is_some_and(|total| end > total) {
            return Err(TransferError::Failed(
                "Server sent more data than expected".into(),
            ));
        }
        self.file.write_all(bytes).await.map_err(|error| {
            TransferError::Failed(format!("Failed to write download data: {error}"))
        })?;
        self.downloaded = end;
        Ok(())
    }

    async fn report<Report: Future<Output = Result<(), String>> + Send>(
        &mut self,
        checkpoint: bool,
        report: &mut impl FnMut(Progress) -> Report,
    ) -> Result<(), TransferError> {
        let now = Instant::now();
        let (sample_at, sample_bytes) = self.sample;
        let elapsed = now.duration_since(sample_at);
        if !checkpoint && elapsed < Duration::from_millis(350) {
            return Ok(());
        }
        self.sample = (now, self.downloaded);
        let bytes_per_second = if checkpoint {
            0.0
        } else {
            (self.downloaded - sample_bytes) as f64 / elapsed.as_secs_f64()
        };
        report(Progress {
            downloaded: self.downloaded,
            total: self.total.unwrap_or(0),
            validator: self.validator.clone(),
            bytes_per_second,
            transfer_lanes: self.transfer_lanes,
            suggested_filename: self.suggested_filename.clone(),
        })
        .await
        .map_err(TransferError::Failed)
    }
}

struct RateLimiter {
    bytes_per_second: u64,
    next_allowed: Mutex<Instant>,
}

impl RateLimiter {
    fn new(bytes_per_second: u64) -> Option<Arc<Self>> {
        (bytes_per_second > 0).then(|| {
            Arc::new(Self {
                bytes_per_second,
                next_allowed: Mutex::new(Instant::now()),
            })
        })
    }

    async fn throttle(
        &self,
        bytes: usize,
        cancelled: &mut watch::Receiver<bool>,
    ) -> Result<(), TransferError> {
        if bytes == 0 || self.bytes_per_second == 0 {
            return Ok(());
        }
        let delay = {
            let mut next = self.next_allowed.lock().await;
            let now = Instant::now();
            let base = if *next > now { *next } else { now };
            let slice = Duration::from_secs_f64(bytes as f64 / self.bytes_per_second as f64);
            let target = base + slice;
            *next = target;
            target.saturating_duration_since(now)
        };
        if delay.is_zero() {
            return Ok(());
        }
        tokio::select! {
            biased;
            _ = cancelled.wait_for(|value| *value) => Err(TransferError::Interrupted),
            _ = tokio::time::sleep(delay) => Ok(()),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn download<Report: Future<Output = Result<(), String>> + Send>(
    url: &str,
    proxy: &str,
    path: &Path,
    validator: Option<String>,
    max_connections: u64,
    speed_limit_bytes_per_sec: u64,
    cancelled: &mut watch::Receiver<bool>,
    report: impl FnMut(Progress) -> Report,
) -> Result<(), TransferError> {
    download_with_headers(
        url,
        proxy,
        &HashMap::new(),
        path,
        validator,
        max_connections,
        speed_limit_bytes_per_sec,
        cancelled,
        report,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn download_with_headers<Report: Future<Output = Result<(), String>> + Send>(
    url: &str,
    proxy: &str,
    headers: &HashMap<String, String>,
    path: &Path,
    mut validator: Option<String>,
    max_connections: u64,
    speed_limit_bytes_per_sec: u64,
    cancelled: &mut watch::Receiver<bool>,
    mut report: impl FnMut(Progress) -> Report,
) -> Result<(), TransferError> {
    let client = download_client(proxy, headers)?;
    let max_connections = max_connections.max(1);
    let rate_limiter = RateLimiter::new(speed_limit_bytes_per_sec);
    let mut allow_parallel = max_connections > 1;
    loop {
        let existing = match tokio::fs::metadata(path).await {
            Ok(metadata) => metadata.len(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
            Err(error) => {
                return Err(TransferError::Failed(format!(
                    "Failed to read partial file: {error}"
                )))
            }
        };
        let (mut response, downloaded, total) =
            prepare_transfer(&client, url, existing, validator.as_deref(), cancelled).await?;
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .append(downloaded > 0)
            .truncate(downloaded == 0)
            .open(path)
            .await
            .map_err(|error| {
                TransferError::Failed(format!("Failed to open partial file: {error}"))
            })?;
        let range_source = total
            .filter(|total| allow_parallel && total.saturating_sub(downloaded) >= MIN_PARALLEL_SIZE)
            .filter(|_| identity_encoding(&response))
            .filter(|_| {
                downloaded > 0
                    || response
                        .headers()
                        .get(ACCEPT_RANGES)
                        .and_then(|value| value.to_str().ok())
                        .is_some_and(|value| {
                            value
                                .split(',')
                                .any(|unit| unit.trim().eq_ignore_ascii_case("bytes"))
                        })
            })
            .and_then(|total| {
                strong_etag(&response).map(|etag| RangeSource {
                    url: response.url().clone(),
                    etag: etag.clone(),
                    total,
                })
            });
        let effective_connections = range_source
            .as_ref()
            .map(|source| {
                let remaining_chunks = source
                    .total
                    .saturating_sub(downloaded)
                    .div_ceil(RANGE_SIZE)
                    .max(1);
                max_connections.min(remaining_chunks)
            })
            .unwrap_or(1);
        let mut partial = PartialFile {
            file,
            downloaded,
            total,
            validator: response_validator(&response),
            suggested_filename: response_suggested_filename(&response),
            sample: (Instant::now(), downloaded),
            transfer_lanes: Some(effective_connections),
        };
        partial.report(true, &mut report).await?;

        let result = if let Some(source) = range_source {
            drop(response);
            download_ranges(
                &client,
                source,
                effective_connections,
                rate_limiter.clone(),
                &mut partial,
                cancelled,
                &mut report,
            )
            .await
        } else {
            stream_response(
                &mut response,
                rate_limiter.as_deref(),
                &mut partial,
                cancelled,
                &mut report,
            )
            .await
            .map(|()| true)
        };
        let flushed = partial.file.flush().await;
        let completed = result?;
        flushed.map_err(|error| {
            TransferError::Failed(format!("Failed to flush partial file: {error}"))
        })?;
        if completed {
            return partial.report(true, &mut report).await;
        }

        // Only the contiguous prefix has reached disk. Verify it again before appending.
        partial.transfer_lanes = None;
        partial.report(true, &mut report).await?;
        validator = partial.validator;
        allow_parallel = false;
    }
}

fn download_client(proxy: &str, headers: &HashMap<String, String>) -> Result<Client, TransferError> {
    build_http_client_with_headers(proxy, "SuperDownloader/0.2", headers)
        .map_err(|error| TransferError::Failed(error.to_string()))
}

async fn prepare_transfer(
    client: &Client,
    url: &str,
    existing: u64,
    validator: Option<&str>,
    cancelled: &mut watch::Receiver<bool>,
) -> Result<(Response, u64, Option<u64>), TransferError> {
    let request = client.get(url).header(ACCEPT_ENCODING, "identity");
    let response = if existing > 0 {
        let ranged = client
            .get(url)
            .header(ACCEPT_ENCODING, "identity")
            .header(RANGE, format!("bytes={existing}-"));
        let response = send_request(ranged, cancelled).await?;
        let validator_matches = validator
            .is_none_or(|expected| response_validator(&response).as_deref() == Some(expected));
        if let Some((start, end, total)) = content_range(&response) {
            if start == existing && end + 1 == total && validator_matches {
                return Ok((response, existing, Some(total)));
            }
        }
        if response.status() == StatusCode::OK {
            response
        } else {
            drop(response);
            send_request(request, cancelled).await?
        }
    } else {
        send_request(request, cancelled).await?
    };
    if !response.status().is_success() || response.status() == StatusCode::PARTIAL_CONTENT {
        return Err(TransferError::Failed(format!(
            "Server returned HTTP {}",
            response.status()
        )));
    }
    let total = response.content_length();
    Ok((response, 0, total))
}

async fn send_request(
    request: reqwest::RequestBuilder,
    cancelled: &mut watch::Receiver<bool>,
) -> Result<Response, TransferError> {
    tokio::select! {
        biased;
        _ = cancelled.wait_for(|value| *value) => Err(TransferError::Interrupted),
        response = request.send() => response.map_err(|error| TransferError::Failed(format!("Request failed: {error}"))),
    }
}

async fn stream_response<Report: Future<Output = Result<(), String>> + Send>(
    response: &mut Response,
    rate_limiter: Option<&RateLimiter>,
    partial: &mut PartialFile,
    cancelled: &mut watch::Receiver<bool>,
    report: &mut impl FnMut(Progress) -> Report,
) -> Result<(), TransferError> {
    loop {
        let chunk = tokio::select! {
            biased;
            _ = cancelled.wait_for(|value| *value) => return Err(TransferError::Interrupted),
            chunk = response.chunk() => chunk,
        };
        let Some(chunk) = chunk
            .map_err(|error| TransferError::Failed(format!("Network read failed: {error}")))?
        else {
            break;
        };
        if let Some(limiter) = rate_limiter {
            limiter.throttle(chunk.len(), cancelled).await?;
        }
        partial.append(&chunk).await?;
        partial.report(false, report).await?;
    }
    if partial
        .total
        .is_some_and(|total| total != partial.downloaded)
    {
        return Err(TransferError::Failed(
            "Download ended before the expected size".into(),
        ));
    }
    Ok(())
}

#[derive(Clone)]
struct RangeSource {
    url: Url,
    etag: HeaderValue,
    total: u64,
}

async fn download_ranges<Report: Future<Output = Result<(), String>> + Send>(
    client: &Client,
    source: RangeSource,
    max_connections: u64,
    rate_limiter: Option<Arc<RateLimiter>>,
    partial: &mut PartialFile,
    cancelled: &mut watch::Receiver<bool>,
    report: &mut impl FnMut(Progress) -> Report,
) -> Result<bool, TransferError> {
    let total = source.total;
    let mut workers = JoinSet::new();
    let mut ready = BTreeMap::new();
    let mut next = partial.downloaded;
    while partial.downloaded < total {
        let limit = total.min(
            partial
                .downloaded
                .saturating_add(RANGE_SIZE.saturating_mul(max_connections)),
        );
        while next < limit {
            let end = total.min(next.saturating_add(RANGE_SIZE)) - 1;
            let start = next;
            let request = client
                .get(source.url.clone())
                .header(ACCEPT_ENCODING, "identity")
                .header(IF_RANGE, source.etag.clone())
                .header(RANGE, format!("bytes={start}-{end}"));
            let source = source.clone();
            let limiter = rate_limiter.clone();
            let mut worker_cancelled = cancelled.clone();
            workers.spawn(async move {
                let bytes =
                    fetch_range(request, &source, start, end, limiter, &mut worker_cancelled).await;
                (start, bytes)
            });
            next = end + 1;
        }

        let joined = tokio::select! {
            biased;
            _ = cancelled.wait_for(|value| *value) => return Err(TransferError::Interrupted),
            joined = workers.join_next() => joined,
        };
        let Some(Ok((start, Some(bytes)))) = joined else {
            workers.shutdown().await;
            return Ok(false);
        };
        ready.insert(start, bytes);
        // Keep the .part file as a prefix so its length remains a safe resume offset.
        while let Some(bytes) = ready.remove(&partial.downloaded) {
            if *cancelled.borrow() {
                return Err(TransferError::Interrupted);
            }
            partial.append(&bytes).await?;
            partial.report(false, report).await?;
        }
    }
    Ok(true)
}

async fn fetch_range(
    request: reqwest::RequestBuilder,
    source: &RangeSource,
    start: u64,
    end: u64,
    rate_limiter: Option<Arc<RateLimiter>>,
    cancelled: &mut watch::Receiver<bool>,
) -> Option<Vec<u8>> {
    let mut response = request.send().await.ok()?;
    if response.url() != &source.url
        || strong_etag(&response) != Some(&source.etag)
        || !identity_encoding(&response)
        || content_range(&response) != Some((start, end, source.total))
    {
        return None;
    }
    let length = (end - start + 1) as usize;
    let mut bytes = Vec::with_capacity(length);
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > length - bytes.len() {
            return None;
        }
        if let Some(limiter) = rate_limiter.as_deref() {
            limiter.throttle(chunk.len(), cancelled).await.ok()?;
        }
        bytes.extend_from_slice(&chunk);
    }
    (bytes.len() == length).then_some(bytes)
}

fn content_range(response: &Response) -> Option<(u64, u64, u64)> {
    if response.status() != StatusCode::PARTIAL_CONTENT {
        return None;
    }
    let (unit, value) = response
        .headers()
        .get(CONTENT_RANGE)?
        .to_str()
        .ok()?
        .split_once(' ')?;
    if !unit.eq_ignore_ascii_case("bytes") {
        return None;
    }
    let (range, total) = value.split_once('/')?;
    let (start, end) = range.split_once('-')?;
    let (start, end, total): (u64, u64, u64) =
        (start.parse().ok()?, end.parse().ok()?, total.parse().ok()?);
    if start > end
        || end >= total
        || response
            .content_length()
            .is_some_and(|length| length != end - start + 1)
    {
        return None;
    }
    Some((start, end, total))
}

fn identity_encoding(response: &Response) -> bool {
    response
        .headers()
        .get(CONTENT_ENCODING)
        .is_none_or(|value| value.as_bytes().eq_ignore_ascii_case(b"identity"))
}

fn strong_etag(response: &Response) -> Option<&HeaderValue> {
    response.headers().get(ETAG).filter(|etag| {
        let bytes = etag.as_bytes();
        bytes.len() >= 2
            && bytes.first() == Some(&b'"')
            && bytes.last() == Some(&b'"')
            && bytes[1..bytes.len() - 1]
                .iter()
                .all(|byte| *byte == 0x21 || (0x23..=0x7e).contains(byte) || *byte >= 0x80)
    })
}

fn response_validator(response: &Response) -> Option<String> {
    let etag = strong_etag(response)?;
    let mut hash = Sha256::new();
    hash.update(response.url().as_str());
    hash.update([0]);
    hash.update(etag.as_bytes());
    Some(format!("{:x}", hash.finalize()))
}

fn response_suggested_filename(response: &Response) -> Option<String> {
    if let Some(header_value) = response.headers().get(CONTENT_DISPOSITION) {
        let bytes = header_value.as_bytes();
        let decoded = match std::str::from_utf8(bytes) {
            Ok(text) => text.to_string(),
            Err(_) => bytes.iter().map(|&byte| char::from(byte)).collect(),
        };
        if let Some(filename) = parse_content_disposition_filename(&decoded) {
            return Some(filename);
        }
    }
    filename_from_url_query(response.url())
}

pub fn filename_from_url_query(url: &Url) -> Option<String> {
    let mut fallback_filename = None;
    for (key, value) in url.query_pairs() {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }
        if key.eq_ignore_ascii_case("response-content-disposition")
            || key.eq_ignore_ascii_case("rscd")
            || key.eq_ignore_ascii_case("content-disposition")
        {
            if let Some(filename) = parse_content_disposition_filename(trimmed) {
                return Some(filename);
            }
        } else if fallback_filename.is_none()
            && (key.eq_ignore_ascii_case("attname") || key.eq_ignore_ascii_case("filename"))
        {
            fallback_filename = clean_basename(trimmed);
        }
    }
    fallback_filename
}

pub fn parse_content_disposition_filename(header_value: &str) -> Option<String> {
    let mut extended_filename = None;
    let mut plain_filename = None;

    for part in split_header_params(header_value) {
        let Some((raw_key, raw_val)) = part.split_once('=') else {
            continue;
        };
        let key = raw_key.trim();
        let val = raw_val.trim();
        if val.is_empty() {
            continue;
        }

        if key.eq_ignore_ascii_case("filename*") {
            if let Some(decoded) = decode_rfc5987_value(val).and_then(|name| clean_basename(&name))
            {
                extended_filename = Some(decoded);
            }
        } else if key.eq_ignore_ascii_case("filename") && plain_filename.is_none() {
            let unquoted = unquote_header_value(val);
            let decoded = if unquoted.contains('%') {
                percent_decode_utf8(&unquoted)
            } else {
                unquoted
            };
            plain_filename = clean_basename(&decoded);
        }
    }

    extended_filename.or(plain_filename)
}

pub fn percent_decode_utf8(input: &str) -> String {
    let decoded = percent_decode_bytes(input);
    String::from_utf8(decoded).unwrap_or_else(|_| input.to_string())
}

fn split_header_params(input: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut in_quotes = false;
    let mut escaped = false;

    for (index, ch) in input.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_quotes && ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
            continue;
        }
        if ch == ';' && !in_quotes {
            parts.push(&input[start..index]);
            start = index + 1;
        }
    }
    parts.push(&input[start..]);
    parts
}

fn unquote_header_value(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        let inner = &trimmed[1..trimmed.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut escaped = false;
        for ch in inner.chars() {
            if escaped {
                out.push(ch);
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else {
                out.push(ch);
            }
        }
        if escaped {
            out.push('\\');
        }
        out
    } else {
        trimmed.to_string()
    }
}

fn decode_rfc5987_value(value: &str) -> Option<String> {
    let unquoted = unquote_header_value(value);
    let (charset, rest) = unquoted.split_once('\'')?;
    let (_lang, encoded) = rest.split_once('\'')?;
    let bytes = percent_decode_bytes(encoded);
    if charset.eq_ignore_ascii_case("iso-8859-1")
        || charset.eq_ignore_ascii_case("latin1")
        || charset.eq_ignore_ascii_case("latin-1")
    {
        Some(bytes.into_iter().map(char::from).collect())
    } else {
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
}

fn percent_decode_bytes(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_value(bytes[i + 1]), hex_value(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn clean_basename(raw: &str) -> Option<String> {
    let basename = raw.rsplit(['/', '\\']).next().unwrap_or(raw).trim();
    if basename.is_empty() || matches!(basename, "." | "..") {
        return None;
    }
    Some(basename.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::ready;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncBufReadExt, BufReader};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::sync::Barrier;
    use tokio::task::JoinHandle;

    struct TestServer {
        url: String,
        data: Arc<Vec<u8>>,
        ranges: Arc<Mutex<Vec<(u64, Option<u64>)>>>,
        task: JoinHandle<()>,
    }

    impl TestServer {
        async fn start(ignore_bounded_ranges: bool, pause_first_wave: bool) -> Self {
            const TEST_CONCURRENCY: u64 = 4;
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/file", listener.local_addr().unwrap());
            let data = Arc::new(
                (0..RANGE_SIZE * TEST_CONCURRENCY + RANGE_SIZE + 173)
                    .map(|index| (index % 251) as u8)
                    .collect::<Vec<_>>(),
            );
            let ranges = Arc::new(Mutex::new(Vec::new()));
            let task = tokio::spawn({
                let data = data.clone();
                let ranges = ranges.clone();
                async move {
                    let first_wave = Arc::new(Barrier::new(TEST_CONCURRENCY as usize));
                    let resuming = Arc::new(AtomicBool::new(false));
                    while let Ok((socket, _)) = listener.accept().await {
                        let (data, ranges, first_wave, resuming) = (
                            data.clone(),
                            ranges.clone(),
                            first_wave.clone(),
                            resuming.clone(),
                        );
                        tokio::spawn(async move {
                            let mut socket = BufReader::new(socket);
                            let mut range = None;
                            loop {
                                let mut line = String::new();
                                if socket.read_line(&mut line).await.unwrap_or(0) == 0 {
                                    return;
                                }
                                if line == "\r\n" {
                                    break;
                                }
                                if let Some((name, value)) = line.split_once(':') {
                                    if name.eq_ignore_ascii_case("range") {
                                        let value = value.trim().strip_prefix("bytes=").unwrap();
                                        let (start, end) = value.split_once('-').unwrap();
                                        range = Some((
                                            start.parse::<u64>().unwrap(),
                                            end.parse::<u64>().ok(),
                                        ));
                                    }
                                }
                            }
                            if let Some(range) = range {
                                ranges.lock().unwrap().push(range);
                                if range.1.is_none() {
                                    resuming.store(true, Ordering::Relaxed);
                                }
                            }
                            if pause_first_wave && !resuming.load(Ordering::Relaxed) {
                                if let Some((start, Some(_))) = range {
                                    if start < RANGE_SIZE * TEST_CONCURRENCY {
                                        first_wave.wait().await;
                                        let delay = if start == 0 { 400 } else { 2_000 };
                                        tokio::time::sleep(Duration::from_millis(delay)).await;
                                    }
                                }
                            }
                            let range =
                                range.filter(|(_, end)| !ignore_bounded_ranges || end.is_none());
                            let _ = send_response(socket.into_inner(), &data, range).await;
                        });
                    }
                }
            });
            Self {
                url,
                data,
                ranges,
                task,
            }
        }
    }

    impl Drop for TestServer {
        fn drop(&mut self) {
            self.task.abort();
        }
    }

    async fn send_response(
        mut socket: TcpStream,
        data: &[u8],
        range: Option<(u64, Option<u64>)>,
    ) -> std::io::Result<()> {
        let total = data.len();
        let (status, content_range, body) = match range {
            Some((start, end)) => {
                let start = start as usize;
                let end = end.map_or(total - 1, |end| end as usize);
                (
                    "206 Partial Content",
                    format!("Content-Range: bytes {start}-{end}/{total}\r\n"),
                    &data[start..=end],
                )
            }
            None => ("200 OK", String::new(), data),
        };
        let headers = format!(
            "HTTP/1.1 {status}\r\nConnection: close\r\nAccept-Ranges: bytes\r\nETag: \"version\"\r\n{content_range}Content-Length: {}\r\n\r\n",
            body.len()
        );
        socket.write_all(headers.as_bytes()).await?;
        socket.write_all(body).await
    }

    struct TempFile(PathBuf);

    impl TempFile {
        fn new() -> Self {
            Self(
                std::env::temp_dir().join(format!("superdownloader-{}.part", uuid::Uuid::new_v4())),
            )
        }
    }

    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    #[tokio::test]
    async fn downloads_four_ranges_concurrently_and_resumes_from_the_ordered_prefix() {
        let part = TempFile::new();
        let server = TestServer::start(false, true).await;
        let (pause, mut cancelled) = watch::channel(false);
        let mut validator = None;
        let mut initial_lanes = None;

        let interrupted = tokio::time::timeout(
            Duration::from_secs(5),
            download(&server.url, "", &part.0, None, 4, 0, &mut cancelled, |progress| {
                validator = progress.validator;
                if initial_lanes.is_none() {
                    initial_lanes = progress.transfer_lanes;
                }
                if progress.downloaded > 0 {
                    pause.send(true).unwrap();
                }
                ready(Ok(()))
            }),
        )
        .await
        .unwrap();

        assert!(
            matches!(interrupted, Err(TransferError::Interrupted)),
            "{interrupted:?}"
        );
        assert!(validator.is_some());
        assert_eq!(initial_lanes, Some(4));
        assert_eq!(
            tokio::fs::read(&part.0).await.unwrap(),
            server.data[..RANGE_SIZE as usize]
        );
        let mut first_ranges = server.ranges.lock().unwrap().clone();
        first_ranges.sort_unstable();
        assert_eq!(
            first_ranges,
            (0..4)
                .map(|index| (index * RANGE_SIZE, Some((index + 1) * RANGE_SIZE - 1)))
                .collect::<Vec<_>>()
        );

        let (_pause, mut cancelled) = watch::channel(false);
        tokio::time::timeout(
            Duration::from_secs(5),
            download(&server.url, "", &part.0, validator, 4, 0, &mut cancelled, |_| {
                ready(Ok(()))
            }),
        )
        .await
        .unwrap()
        .unwrap();
        assert!(server.ranges.lock().unwrap().contains(&(RANGE_SIZE, None)));
        assert_eq!(tokio::fs::read(&part.0).await.unwrap(), *server.data);
    }

    #[tokio::test]
    async fn replaces_a_stale_prefix_and_falls_back_when_the_server_ignores_ranges() {
        let part = TempFile::new();
        let server = TestServer::start(true, false).await;
        let stale = b"stale prefix";
        tokio::fs::write(&part.0, stale).await.unwrap();
        let (_pause, mut cancelled) = watch::channel(false);
        let mut reported_lanes = Vec::new();
        download(
            &server.url,
            "",
            &part.0,
            Some("old validator".into()),
            4,
            0,
            &mut cancelled,
            |progress| {
                if reported_lanes.last() != Some(&progress.transfer_lanes) {
                    reported_lanes.push(progress.transfer_lanes);
                }
                ready(Ok(()))
            },
        )
        .await
        .unwrap();

        let ranges = server.ranges.lock().unwrap();
        assert_eq!(ranges.first(), Some(&(stale.len() as u64, None)));
        assert!(ranges.iter().any(|(_, end)| end.is_some()));
        assert_eq!(reported_lanes, [Some(4), None, Some(1)]);
        assert_eq!(std::fs::read(&part.0).unwrap(), *server.data);
    }

    #[tokio::test]
    async fn uses_single_stream_when_concurrency_is_one() {
        let part = TempFile::new();
        let server = TestServer::start(false, false).await;
        let (_pause, mut cancelled) = watch::channel(false);
        let mut reported_lanes = Vec::new();

        download(&server.url, "", &part.0, None, 1, 0, &mut cancelled, |progress| {
            if reported_lanes.last() != Some(&progress.transfer_lanes) {
                reported_lanes.push(progress.transfer_lanes);
            }
            ready(Ok(()))
        })
        .await
        .unwrap();

        assert!(server.ranges.lock().unwrap().is_empty());
        assert_eq!(reported_lanes, [Some(1)]);
        assert_eq!(std::fs::read(&part.0).unwrap(), *server.data);
    }

    #[test]
    fn parses_content_disposition_and_query_filenames() {
        assert_eq!(
            parse_content_disposition_filename(
                "attachment; filename=Strata-0.2.32-windows-x64-setup.exe"
            )
            .as_deref(),
            Some("Strata-0.2.32-windows-x64-setup.exe")
        );
        assert_eq!(
            parse_content_disposition_filename(
                "attachment; filename=\"fallback.exe\"; filename*=UTF-8''%E5%AE%89%E8%A3%85%E5%8C%85%20v1.exe"
            )
            .as_deref(),
            Some("安装包 v1.exe")
        );
        assert_eq!(
            parse_content_disposition_filename("attachment; filename=\"a;b\\\"c.zip\"").as_deref(),
            Some("a;b\"c.zip")
        );
        assert_eq!(
            parse_content_disposition_filename("attachment; filename=\"../../evil/setup.exe\"")
                .as_deref(),
            Some("setup.exe")
        );

        let github_url = Url::parse(
            "https://release-assets.githubusercontent.com/github-production-release-asset/1385946301/918bd0d3-5b7d-4ada-be50-36a02bba1023?rscd=attachment%3B+filename%3DStrata-0.2.32-windows-x64-setup.exe&response-content-disposition=attachment%3B%20filename%3DStrata-0.2.32-windows-x64-setup.exe",
        )
        .unwrap();
        assert_eq!(
            filename_from_url_query(&github_url).as_deref(),
            Some("Strata-0.2.32-windows-x64-setup.exe")
        );

        let qiniu_url = Url::parse("https://cdn.example.com/blob123?attname=report.pdf").unwrap();
        assert_eq!(
            filename_from_url_query(&qiniu_url).as_deref(),
            Some("report.pdf")
        );
    }

    #[tokio::test]
    async fn reports_suggested_filename_from_content_disposition_header() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!(
            "http://{}/918bd0d3-5b7d-4ada-be50-36a02bba1023",
            listener.local_addr().unwrap()
        );
        let payload = b"installer-bytes";
        let server_task = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut reader = BufReader::new(&mut socket);
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).await.unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
            }
            let headers = format!(
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Disposition: attachment; filename=Strata-0.2.32-windows-x64-setup.exe\r\nContent-Length: {}\r\n\r\n",
                payload.len()
            );
            socket.write_all(headers.as_bytes()).await.unwrap();
            socket.write_all(payload).await.unwrap();
        });

        let part = TempFile::new();
        let (_pause, mut cancelled) = watch::channel(false);
        let mut suggested = None;

        download(&url, "", &part.0, None, 1, 0, &mut cancelled, |progress| {
            if suggested.is_none() {
                suggested = progress.suggested_filename;
            }
            ready(Ok(()))
        })
        .await
        .unwrap();

        server_task.await.unwrap();
        assert_eq!(
            suggested.as_deref(),
            Some("Strata-0.2.32-windows-x64-setup.exe")
        );
        assert_eq!(std::fs::read(&part.0).unwrap(), payload);
    }
}
