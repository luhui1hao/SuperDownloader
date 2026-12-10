use sd_core::bridge::NoopPlatformBridge;
use sd_core::core::{DownloadProgressEvent, ProgressSink, SuperDownloaderCore};
use sd_core::proxy::builtin_cn_direct_preset;
use std::env;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Help,
    Platforms,
    Parse {
        url: String,
        proxy: String,
        cn_direct: bool,
        json: bool,
    },
    Download {
        url: String,
        output: Option<PathBuf>,
        audio_only: bool,
        proxy: String,
        cn_direct: bool,
    },
    Push {
        url: String,
        host: String,
        port: u16,
        token: String,
        mode: String,
    },
}

struct StderrProgress;

impl ProgressSink for StderrProgress {
    fn on_progress(&self, event: DownloadProgressEvent) {
        if event.total_bytes > 0 {
            let pct = (event.downloaded_bytes as f64 / event.total_bytes as f64) * 100.0;
            let mbps = event.bytes_per_second / (1024.0 * 1024.0);
            eprint!("\rDownloading: {pct:5.1}% ({mbps:.2} MB/s)   ");
        }
    }
}

fn parse_args(args: &[String]) -> Result<Command, String> {
    if args.len() < 2 {
        return Ok(Command::Help);
    }
    match args[1].as_str() {
        "-h" | "--help" | "help" => Ok(Command::Help),
        "platforms" => Ok(Command::Platforms),
        "parse" => {
            let url = args
                .get(2)
                .filter(|s| !s.starts_with('-'))
                .cloned()
                .ok_or_else(|| "Usage: sd parse <url> [--proxy URL] [--cn-direct] [--json]".to_string())?;
            let mut proxy = String::new();
            let mut cn_direct = false;
            let mut json = false;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--proxy" => {
                        i += 1;
                        proxy = args.get(i).cloned().unwrap_or_default();
                    }
                    "--cn-direct" => cn_direct = true,
                    "--json" => json = true,
                    _ => {}
                }
                i += 1;
            }
            Ok(Command::Parse {
                url,
                proxy,
                cn_direct,
                json,
            })
        }
        "download" => {
            let url = args
                .get(2)
                .filter(|s| !s.starts_with('-'))
                .cloned()
                .ok_or_else(|| {
                    "Usage: sd download <url> [-o OUTPUT] [--audio-only] [--proxy URL] [--cn-direct]"
                        .to_string()
                })?;
            let mut output = None;
            let mut audio_only = false;
            let mut proxy = String::new();
            let mut cn_direct = false;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "-o" | "--output" => {
                        i += 1;
                        output = args.get(i).map(PathBuf::from);
                    }
                    "--audio-only" => audio_only = true,
                    "--proxy" => {
                        i += 1;
                        proxy = args.get(i).cloned().unwrap_or_default();
                    }
                    "--cn-direct" => cn_direct = true,
                    _ => {}
                }
                i += 1;
            }
            Ok(Command::Download {
                url,
                output,
                audio_only,
                proxy,
                cn_direct,
            })
        }
        "push" => {
            let url = args
                .get(2)
                .filter(|s| !s.starts_with('-'))
                .cloned()
                .ok_or_else(|| {
                    "Usage: sd push <url> [--host 127.0.0.1] [--port 17890] [--token TOKEN] [--mode media|file|torrent]"
                        .to_string()
                })?;
            let mut host = "127.0.0.1".to_string();
            let mut port = 17890u16;
            let mut token = env::var("SD_API_TOKEN").unwrap_or_default();
            let mut mode = "media".to_string();
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--host" => {
                        i += 1;
                        if let Some(h) = args.get(i) {
                            host = h.clone();
                        }
                    }
                    "--port" => {
                        i += 1;
                        if let Some(p) = args.get(i).and_then(|s| s.parse::<u16>().ok()) {
                            port = p;
                        }
                    }
                    "--token" => {
                        i += 1;
                        if let Some(t) = args.get(i) {
                            token = t.clone();
                        }
                    }
                    "--mode" => {
                        i += 1;
                        if let Some(m) = args.get(i) {
                            mode = m.clone();
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            Ok(Command::Push {
                url,
                host,
                port,
                token,
                mode,
            })
        }
        other => Err(format!("Unknown subcommand '{other}'. Run 'sd --help'.")),
    }
}

fn print_help() {
    println!(
        "SuperDownloader CLI (sd)

USAGE:
  sd platforms
  sd parse <url> [--proxy URL] [--cn-direct] [--json]
  sd download <url> [-o OUTPUT] [--audio-only] [--proxy URL] [--cn-direct]
  sd push <url> [--host 127.0.0.1] [--port 17890] [--token TOKEN] [--mode media|file|torrent]"
    );
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().collect();
    let cmd = match parse_args(&args) {
        Ok(c) => c,
        Err(msg) => {
            eprintln!("Error: {msg}");
            std::process::exit(2);
        }
    };

    let core = SuperDownloaderCore::new(Arc::new(NoopPlatformBridge));

    match cmd {
        Command::Help => print_help(),
        Command::Platforms => {
            for p in core.supported_platforms() {
                println!("{p}");
            }
        }
        Command::Parse {
            url,
            proxy,
            cn_direct,
            json,
        } => {
            if !proxy.is_empty() {
                core.set_proxy(proxy).await;
            }
            if cn_direct {
                core.set_proxy_rules(builtin_cn_direct_preset()).await;
            }
            match core.parse_url(&url).await {
                Ok(col) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&col).unwrap_or_default());
                    } else {
                        println!("[{}] {}", col.platform, col.title);
                        if let Some(author) = col.author {
                            println!("Author: {author}");
                        }
                        println!("Items: {}", col.items.len());
                        for item in &col.items {
                            println!("  #{} ({:?}) - {} stream(s)", item.index, item.kind, item.streams.len());
                            for s in &item.streams {
                                println!(
                                    "    - {} [{}] {}",
                                    s.id,
                                    s.ext,
                                    s.label.as_deref().unwrap_or("")
                                );
                            }
                        }
                    }
                }
                Err(err) => {
                    eprintln!("Parse failed: {err}");
                    std::process::exit(1);
                }
            }
        }
        Command::Download {
            url,
            output,
            audio_only,
            proxy,
            cn_direct,
        } => {
            if !proxy.is_empty() {
                core.set_proxy(proxy).await;
            }
            if cn_direct {
                core.set_proxy_rules(builtin_cn_direct_preset()).await;
            }
            let col = match core.parse_url(&url).await {
                Ok(c) => c,
                Err(err) => {
                    eprintln!("Parse failed: {err}");
                    std::process::exit(1);
                }
            };
            let Some(item) = col.items.first() else {
                eprintln!("No downloadable media items found.");
                std::process::exit(1);
            };
            let Some(stream) = item.streams.first() else {
                eprintln!("No stream available.");
                std::process::exit(1);
            };
            let ext = if audio_only && stream.audio_url.is_some() {
                "m4a"
            } else {
                stream.ext.as_str()
            };
            let out_path = output.unwrap_or_else(|| {
                let safe: String = col
                    .title
                    .chars()
                    .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
                    .take(64)
                    .collect();
                PathBuf::from(format!("{}.{ext}", if safe.trim().is_empty() { "download" } else { safe.trim() }))
            });
            let task_id = uuid::Uuid::new_v4().to_string();
            let sink: Arc<dyn ProgressSink> = Arc::new(StderrProgress);
            let res = if audio_only {
                core.download_audio_only(&task_id, stream, &out_path, Some(sink))
                    .await
            } else {
                core.download_stream_resumable(&task_id, stream, &out_path, Some(sink))
                    .await
            };
            eprintln!();
            match res {
                Ok(saved) => println!("Saved: {}", saved.display()),
                Err(err) => {
                    eprintln!("Download failed: {err}");
                    std::process::exit(1);
                }
            }
        }
        Command::Push {
            url,
            host,
            port,
            token,
            mode,
        } => {
            let endpoint = format!("http://{host}:{port}/api/download");
            let client = reqwest::Client::new();
            let mut req = client
                .post(&endpoint)
                .json(&serde_json::json!({ "url": url, "mode": mode }));
            if !token.is_empty() {
                req = req.header("Authorization", format!("Bearer {token}"));
            }
            match req.send().await {
                Ok(resp) if resp.status().is_success() => {
                    println!("Queued on SuperDownloader desktop ({host}:{port})");
                }
                Ok(resp) => {
                    eprintln!("Desktop API rejected request: HTTP {}", resp.status());
                    std::process::exit(1);
                }
                Err(err) => {
                    eprintln!("Failed to reach SuperDownloader desktop API at {endpoint}: {err}");
                    std::process::exit(1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_subcommands_cleanly() {
        let args: Vec<String> = vec![
            "sd",
            "parse",
            "https://www.bilibili.com/video/BV1xx411c7mD",
            "--cn-direct",
            "--json",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        assert_eq!(
            parse_args(&args).unwrap(),
            Command::Parse {
                url: "https://www.bilibili.com/video/BV1xx411c7mD".to_string(),
                proxy: String::new(),
                cn_direct: true,
                json: true,
            }
        );

        let push_args: Vec<String> = vec![
            "sd",
            "push",
            "https://youtu.be/dQw4w9WgXcQ",
            "--port",
            "18080",
            "--token",
            "abc",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        assert_eq!(
            parse_args(&push_args).unwrap(),
            Command::Push {
                url: "https://youtu.be/dQw4w9WgXcQ".to_string(),
                host: "127.0.0.1".to_string(),
                port: 18080,
                token: "abc".to_string(),
                mode: "media".to_string(),
            }
        );
    }
}
