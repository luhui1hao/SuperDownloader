use serde::Deserialize;
use std::cmp::Ordering;
use std::ffi::OsStr;
use std::path::Path;
use tokio::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const RESOLVER_SCRIPT: &str = r#"
const [answerId, proxy] = Deno.args;
if (!/^\d+$/.test(answerId || "")) throw new Error("Invalid Zhihu answer ID");

const client = proxy
  ? Deno.createHttpClient({ proxy: { url: proxy } })
  : undefined;
const headers = { "user-agent": "ZhihuHybrid Default" };

async function fetchJson(url) {
  const response = await fetch(url, { client, headers });
  if (!response.ok) {
    const detail = (await response.text()).slice(0, 240);
    throw new Error(`Zhihu API returned ${response.status}: ${detail}`);
  }
  return await response.json();
}

const include = encodeURIComponent("content,excerpt,question,author");
const answer = await fetchJson(
  `https://api.zhihu.com/answers/${answerId}?include=${include}`,
);
const content = answer.content || "";
const videoMatch =
  content.match(/data-lens-id=["'](\d+)["']/i) ||
  content.match(/zhihu\.com\/(?:z?video)\/(\d+)/i);
if (!videoMatch) throw new Error("No video was found in this Zhihu answer");

const videoId = videoMatch[1];
const video = await fetchJson(
  `https://lens.zhihu.com/api/v4/videos/${videoId}`,
);
const qualityRank = { LD: 0, SD: 1, HD: 2, FULL_HD: 3, UHD: 4 };
const byUrl = new Map();
for (const [quality, item] of Object.entries(video.playlist || {})) {
  if (!item?.play_url) continue;
  const current = byUrl.get(item.play_url);
  if (!current || (qualityRank[quality] ?? 0) > (qualityRank[current.quality] ?? 0)) {
    byUrl.set(item.play_url, {
      quality,
      url: item.play_url,
      ext: item.format || "mp4",
      width: item.width ?? null,
      height: item.height ?? null,
      fps: item.fps ?? null,
      filesize: item.size ?? null,
      duration: item.duration ?? null,
      bitrate: item.bitrate ?? null,
    });
  }
}
const formats = [...byUrl.values()];
if (!formats.length) throw new Error("Zhihu returned no playable video formats");

console.log(JSON.stringify({
  answer_id: answerId,
  video_id: videoId,
  title: answer.question?.title || video.title || `Zhihu answer ${answerId}`,
  uploader: answer.author?.name || null,
  thumbnail: video.cover_url || null,
  formats,
}));
"#;

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct ZhihuAnswer {
    pub answer_id: String,
    pub video_id: String,
    pub title: String,
    pub uploader: Option<String>,
    pub thumbnail: Option<String>,
    pub formats: Vec<ZhihuFormat>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct ZhihuFormat {
    pub quality: String,
    pub url: String,
    pub ext: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub filesize: Option<u64>,
    pub duration: Option<f64>,
    pub bitrate: Option<f64>,
}

impl ZhihuAnswer {
    pub(crate) fn select_format(&self, requested: &str) -> Option<&ZhihuFormat> {
        if let Some(quality) = requested.strip_prefix("zhihu-") {
            if let Some(format) = self
                .formats
                .iter()
                .find(|format| format.quality.eq_ignore_ascii_case(quality))
            {
                return Some(format);
            }
        }

        let compare = |left: &&ZhihuFormat, right: &&ZhihuFormat| {
            format_score(left)
                .partial_cmp(&format_score(right))
                .unwrap_or(Ordering::Equal)
        };
        if requested == "worst" {
            self.formats.iter().min_by(compare)
        } else {
            self.formats.iter().max_by(compare)
        }
    }
}

fn format_score(format: &ZhihuFormat) -> f64 {
    let pixels = format.width.unwrap_or_default() as f64 * format.height.unwrap_or_default() as f64;
    pixels * 1_000_000.0 + format.bitrate.unwrap_or_default()
}

pub(crate) fn answer_id(value: &str) -> Option<String> {
    let parsed = url::Url::parse(value).ok()?;
    let host = parsed.host_str()?;
    if host != "zhihu.com" && !host.ends_with(".zhihu.com") {
        return None;
    }

    let segments = parsed.path_segments()?.collect::<Vec<_>>();
    match segments.as_slice() {
        ["question", question_id, "answer", answer_id]
            if is_ascii_id(question_id) && is_ascii_id(answer_id) =>
        {
            Some((*answer_id).to_string())
        }
        _ => None,
    }
}

pub(crate) fn is_answer_url(value: &str) -> bool {
    answer_id(value).is_some()
}

pub(crate) async fn resolve_answer(
    deno_path: Option<&Path>,
    value: &str,
    proxy: &str,
) -> Result<ZhihuAnswer, String> {
    let answer_id = answer_id(value).ok_or_else(|| "Invalid Zhihu answer URL".to_string())?;
    let deno_path =
        deno_path.ok_or_else(|| "Deno is required to parse Zhihu answer links".to_string())?;
    let output = hidden_command(deno_path)
        .args(["eval", RESOLVER_SCRIPT, "--", &answer_id, proxy])
        .output()
        .await
        .map_err(|error| format!("Failed to start the Zhihu resolver: {error}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Unable to parse Zhihu answer: {}",
            stderr.trim().lines().last().unwrap_or("unknown error")
        ));
    }

    serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("Invalid response from the Zhihu resolver: {error}"))
}

fn hidden_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command.kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

fn is_ascii_id(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORTED_URL: &str =
        "https://www.zhihu.com/question/641916009/answer/2062868869061021729";

    fn answer_fixture() -> ZhihuAnswer {
        serde_json::from_str(
            r#"{
                "answer_id":"2062868869061021729",
                "video_id":"2062868830582485823",
                "title":"AI question",
                "uploader":"ZLKCJNB",
                "thumbnail":"https://pic.zhimg.com/cover.jpg",
                "formats":[
                    {"quality":"SD","url":"https://video.example/sd.mp4","ext":"mp4","width":478,"height":848,"fps":30,"filesize":1484517,"duration":28.398,"bitrate":418},
                    {"quality":"HD","url":"https://video.example/hd.mp4","ext":"mp4","width":720,"height":1280,"fps":30,"filesize":2620742,"duration":28.398,"bitrate":738}
                ]
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn recognizes_reported_zhihu_answer_url() {
        assert_eq!(
            answer_id(REPORTED_URL).as_deref(),
            Some("2062868869061021729")
        );
    }

    #[test]
    fn rejects_lookalike_hosts_and_non_answer_pages() {
        assert!(!is_answer_url(
            "https://www.zhihu.com.example/question/641916009/answer/2062868869061021729"
        ));
        assert!(!is_answer_url("https://www.zhihu.com/question/641916009"));
    }

    #[test]
    fn selects_requested_best_and_worst_formats() {
        let answer = answer_fixture();

        assert_eq!(answer.select_format("zhihu-SD").unwrap().quality, "SD");
        assert_eq!(answer.select_format("best").unwrap().quality, "HD");
        assert_eq!(answer.select_format("worst").unwrap().quality, "SD");
    }

    #[tokio::test]
    #[ignore = "requires live Zhihu access and the bundled Deno sidecar"]
    async fn resolves_reported_answer_live() {
        let deno = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("sidecars")
            .join("deno-x86_64-pc-windows-msvc.exe");
        let answer = resolve_answer(Some(&deno), REPORTED_URL, "").await.unwrap();

        assert_eq!(answer.video_id, "2062868830582485823");
        assert!(!answer.formats.is_empty());
    }
}
