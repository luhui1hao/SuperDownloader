use crate::transfer::build_http_client_with_headers;
use crate::transfer::direct::TransferError;
use reqwest::Client;
use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::fs::File;
use tokio::io::AsyncWriteExt;
use tokio::sync::watch;
use tokio::task::JoinSet;
use url::Url;

const MAX_SEGMENT_RETRIES: usize = 3;

#[derive(Debug, Clone)]
pub struct HlsProgress {
    pub completed_segments: u64,
    pub total_segments: u64,
    pub downloaded_bytes: u64,
    pub bytes_per_second: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsVariant {
    pub url: String,
    pub bandwidth: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub codecs: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsMediaPlaylist {
    pub init_segment_url: Option<String>,
    pub segment_urls: Vec<String>,
}

/// Parses an HLS master playlist (`#EXT-X-STREAM-INF`) into resolved variant entries sorted by bandwidth desc.
pub fn parse_master_playlist(base_url: &str, content: &str) -> Vec<HlsVariant> {
    let Ok(base) = Url::parse(base_url) else {
        return Vec::new();
    };
    let mut variants = Vec::new();
    let lines: Vec<&str> = content.lines().map(str::trim).collect();
    let mut idx = 0;

    while idx < lines.len() {
        let line = lines[idx];
        if let Some(attrs) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            let bandwidth = parse_attr(attrs, "BANDWIDTH")
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
            let (width, height) = parse_attr(attrs, "RESOLUTION")
                .and_then(|res| {
                    let (w, h) = res.split_once('x')?;
                    Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))
                })
                .map(|(w, h)| (Some(w), Some(h)))
                .unwrap_or((None, None));
            let codecs = parse_attr(attrs, "CODECS").map(|c| c.trim_matches('"').to_string());

            idx += 1;
            while idx < lines.len() && (lines[idx].is_empty() || lines[idx].starts_with('#')) {
                idx += 1;
            }
            if let Some(uri) = lines.get(idx) {
                if let Ok(resolved) = base.join(uri) {
                    variants.push(HlsVariant {
                        url: resolved.to_string(),
                        bandwidth,
                        width,
                        height,
                        codecs,
                    });
                }
            }
        }
        idx += 1;
    }

    variants.sort_by(|a, b| b.bandwidth.cmp(&a.bandwidth));
    variants
}

/// Parses an HLS media playlist into optional fMP4 init segment + ordered media segment URLs.
pub fn parse_media_playlist(base_url: &str, content: &str) -> Result<HlsMediaPlaylist, TransferError> {
    let base = Url::parse(base_url)
        .map_err(|error| TransferError::Failed(format!("Invalid HLS playlist URL: {error}")))?;
    let mut init_segment_url = None;
    let mut segment_urls = Vec::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(attrs) = line.strip_prefix("#EXT-X-KEY:") {
            if let Some(method) = parse_attr(attrs, "METHOD") {
                if !method.eq_ignore_ascii_case("NONE") {
                    return Err(TransferError::Failed(format!(
                        "Encrypted HLS streams (METHOD={method}) are not supported yet"
                    )));
                }
            }
            continue;
        }
        if let Some(attrs) = line.strip_prefix("#EXT-X-MAP:") {
            if let Some(uri) = parse_attr(attrs, "URI") {
                let clean_uri = uri.trim_matches('"');
                if let Ok(resolved) = base.join(clean_uri) {
                    init_segment_url = Some(resolved.to_string());
                }
            }
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let resolved = base
            .join(line)
            .map_err(|error| TransferError::Failed(format!("Invalid HLS segment URI: {error}")))?;
        segment_urls.push(resolved.to_string());
    }

    if segment_urls.is_empty() {
        return Err(TransferError::Failed(
            "HLS playlist contained no downloadable segments".to_string(),
        ));
    }

    Ok(HlsMediaPlaylist {
        init_segment_url,
        segment_urls,
    })
}

/// Downloads an HLS (`.m3u8`) master or media playlist concurrently, writing segments in order
/// to `output_path` with bounded memory usage.
pub async fn download_hls<Report: Future<Output = Result<(), String>> + Send>(
    playlist_url: &str,
    proxy: &str,
    headers: &HashMap<String, String>,
    output_path: &Path,
    max_connections: u64,
    cancelled: &mut watch::Receiver<bool>,
    mut report: impl FnMut(HlsProgress) -> Report,
) -> Result<(), TransferError> {
    let client = build_http_client_with_headers(proxy, "SuperDownloader/0.2", headers)
        .map_err(|error| TransferError::Failed(error.to_string()))?;

    let (resolved_url, mut playlist_text) = fetch_text(&client, playlist_url, cancelled).await?;
    let mut media_url = resolved_url;

    // If this is a master playlist, pick the highest-bandwidth variant automatically.
    let variants = parse_master_playlist(&media_url, &playlist_text);
    if let Some(best) = variants.first() {
        let (next_url, next_text) = fetch_text(&client, &best.url, cancelled).await?;
        media_url = next_url;
        playlist_text = next_text;
    }

    let playlist = parse_media_playlist(&media_url, &playlist_text)?;
    let mut all_segments = Vec::with_capacity(
        playlist.segment_urls.len() + usize::from(playlist.init_segment_url.is_some()),
    );
    if let Some(init_url) = playlist.init_segment_url {
        all_segments.push(init_url);
    }
    all_segments.extend(playlist.segment_urls);

    let total_segments = all_segments.len() as u64;
    let concurrency = (max_connections as usize).clamp(1, 16);

    if let Some(parent) = output_path.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|error| {
            TransferError::Failed(format!("Failed to create output directory: {error}"))
        })?;
    }
    let mut file = File::create(output_path).await.map_err(|error| {
        TransferError::Failed(format!("Failed to create HLS output file: {error}"))
    })?;

    let mut workers = JoinSet::new();
    let mut ready: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
    let mut next_to_spawn = 0usize;
    let mut next_to_write = 0usize;
    let mut downloaded_bytes = 0u64;
    let mut last_sample = (Instant::now(), 0u64);

    while next_to_write < all_segments.len() {
        while next_to_spawn < all_segments.len()
            && workers.len() < concurrency
            && next_to_spawn < next_to_write + concurrency * 2
        {
            let seg_index = next_to_spawn;
            let seg_url = all_segments[seg_index].clone();
            let seg_client = client.clone();
            workers.spawn(async move {
                let bytes = fetch_segment_with_retry(&seg_client, &seg_url).await;
                (seg_index, bytes)
            });
            next_to_spawn += 1;
        }

        let joined = tokio::select! {
            biased;
            _ = wait_cancelled(cancelled) => {
                workers.shutdown().await;
                return Err(TransferError::Interrupted);
            }
            joined = workers.join_next() => joined,
        };

        let Some(Ok((seg_index, Ok(bytes)))) = joined else {
            workers.shutdown().await;
            return Err(TransferError::Failed(
                "Failed to download HLS segment".to_string(),
            ));
        };

        ready.insert(seg_index, bytes);
        while let Some(bytes) = ready.remove(&next_to_write) {
            if *cancelled.borrow() {
                workers.shutdown().await;
                return Err(TransferError::Interrupted);
            }
            file.write_all(&bytes).await.map_err(|error| {
                TransferError::Failed(format!("Failed to write HLS segment: {error}"))
            })?;
            downloaded_bytes += bytes.len() as u64;
            next_to_write += 1;

            let now = Instant::now();
            let elapsed = now.duration_since(last_sample.0);
            let is_final = next_to_write == all_segments.len();
            if is_final || elapsed >= Duration::from_millis(250) {
                let bps = if elapsed.as_secs_f64() > 0.0 {
                    (downloaded_bytes - last_sample.1) as f64 / elapsed.as_secs_f64()
                } else {
                    0.0
                };
                last_sample = (now, downloaded_bytes);
                report(HlsProgress {
                    completed_segments: next_to_write as u64,
                    total_segments,
                    downloaded_bytes,
                    bytes_per_second: bps,
                })
                .await
                .map_err(TransferError::Failed)?;
            }
        }
    }

    file.flush()
        .await
        .map_err(|error| TransferError::Failed(format!("Failed to flush HLS file: {error}")))?;
    Ok(())
}

async fn wait_cancelled(cancelled: &mut watch::Receiver<bool>) {
    let _ = cancelled.wait_for(|v| *v).await;
}

async fn fetch_text(
    client: &Client,
    url: &str,
    cancelled: &mut watch::Receiver<bool>,
) -> Result<(String, String), TransferError> {
    let response = tokio::select! {
        biased;
        _ = wait_cancelled(cancelled) => return Err(TransferError::Interrupted),
        resp = client.get(url).send() => resp.map_err(|e| TransferError::Failed(format!("HLS request failed: {e}")))?,
    };
    if !response.status().is_success() {
        return Err(TransferError::Failed(format!(
            "HLS playlist returned HTTP {}",
            response.status()
        )));
    }
    let final_url = response.url().to_string();
    let text = response
        .text()
        .await
        .map_err(|e| TransferError::Failed(format!("Failed to read HLS playlist: {e}")))?;
    Ok((final_url, text))
}

async fn fetch_segment_with_retry(client: &Client, url: &str) -> Result<Vec<u8>, String> {
    let mut last_error = String::new();
    for attempt in 0..MAX_SEGMENT_RETRIES {
        match client.get(url).send().await {
            Ok(resp) if resp.status().is_success() => match resp.bytes().await {
                Ok(bytes) => return Ok(bytes.to_vec()),
                Err(error) => last_error = error.to_string(),
            },
            Ok(resp) => last_error = format!("HTTP {}", resp.status()),
            Err(error) => last_error = error.to_string(),
        }
        if attempt + 1 < MAX_SEGMENT_RETRIES {
            tokio::time::sleep(Duration::from_millis(200 * (attempt as u64 + 1))).await;
        }
    }
    Err(last_error)
}

fn parse_attr<'a>(attrs: &'a str, key: &str) -> Option<&'a str> {
    let mut remaining = attrs;
    while !remaining.is_empty() {
        let remaining_trimmed = remaining.trim_start_matches([',', ' ']);
        let (name, rest) = remaining_trimmed.split_once('=')?;
        let (value, next) = if let Some(after_open_quote) = rest.strip_prefix('"') {
            if let Some(close_quote) = after_open_quote.find('"') {
                (&rest[..close_quote + 2], &after_open_quote[close_quote + 1..])
            } else {
                (rest, "")
            }
        } else if let Some(comma) = rest.find(',') {
            (&rest[..comma], &rest[comma + 1..])
        } else {
            (rest, "")
        };
        if name.trim().eq_ignore_ascii_case(key) {
            return Some(value.trim());
        }
        remaining = next;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::ready;
    use tokio::io::{AsyncBufReadExt, BufReader};
    use tokio::net::TcpListener;

    #[test]
    fn parses_master_and_media_playlists() {
        let master = "\
#EXTM3U
#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360,CODECS=\"avc1.4d401e,mp4a.40.2\"
low/index.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=2500000,RESOLUTION=1280x720,CODECS=\"avc1.64001f,mp4a.40.2\"
high/index.m3u8
";
        let variants = parse_master_playlist("https://cdn.example/video/master.m3u8", master);
        assert_eq!(variants.len(), 2);
        assert_eq!(variants[0].url, "https://cdn.example/video/high/index.m3u8");
        assert_eq!(variants[0].height, Some(720));

        let media = "\
#EXTM3U
#EXT-X-MAP:URI=\"init.mp4\"
#EXTINF:4.0,
seg0.m4s
#EXTINF:4.0,
seg1.m4s
#EXT-X-ENDLIST
";
        let parsed =
            parse_media_playlist("https://cdn.example/video/high/index.m3u8", media).unwrap();
        assert_eq!(
            parsed.init_segment_url.as_deref(),
            Some("https://cdn.example/video/high/init.mp4")
        );
        assert_eq!(
            parsed.segment_urls,
            vec![
                "https://cdn.example/video/high/seg0.m4s",
                "https://cdn.example/video/high/seg1.m4s"
            ]
        );
    }

    #[tokio::test]
    async fn downloads_master_hls_playlist_segments_in_order() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());

        let server = tokio::spawn(async move {
            for _ in 0..5 {
                let (socket, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    let mut reader = BufReader::new(socket);
                    let mut line = String::new();
                    reader.read_line(&mut line).await.unwrap();
                    loop {
                        let mut hdr = String::new();
                        if reader.read_line(&mut hdr).await.unwrap_or(0) == 0 || hdr == "\r\n" {
                            break;
                        }
                    }

                    let body: &[u8] = if line.contains("/master.m3u8") {
                        b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=2000000\nmedia.m3u8\n"
                    } else if line.contains("/media.m3u8") {
                        b"#EXTM3U\n#EXT-X-MAP:URI=\"init.bin\"\n#EXTINF:2.0,\nseg0.ts\n#EXTINF:2.0,\nseg1.ts\n#EXT-X-ENDLIST\n"
                    } else if line.contains("/init.bin") {
                        b"INIT|"
                    } else if line.contains("/seg0.ts") {
                        b"SEG0|"
                    } else {
                        b"SEG1"
                    };

                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let mut socket = reader.into_inner();
                    socket.write_all(header.as_bytes()).await.unwrap();
                    socket.write_all(body).await.unwrap();
                });
            }
        });

        let out = std::env::temp_dir().join(format!("sd-hls-{}.mp4", uuid::Uuid::new_v4()));
        let (_tx, mut rx) = watch::channel(false);
        let mut last_completed = 0;

        download_hls(
            &format!("{base}/master.m3u8"),
            "",
            &HashMap::new(),
            &out,
            3,
            &mut rx,
            |progress| {
                last_completed = progress.completed_segments;
                ready(Ok(()))
            },
        )
        .await
        .unwrap();
        server.await.unwrap();

        assert_eq!(last_completed, 3);
        assert_eq!(std::fs::read(&out).unwrap(), b"INIT|SEG0|SEG1");
        let _ = std::fs::remove_file(out);
    }
}
