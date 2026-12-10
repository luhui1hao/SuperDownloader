use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaToolAction {
    CompatibleMp4,
    ToGif,
    ExtractCover,
    CompressVideo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaToolRequest {
    pub input_path: String,
    pub action: MediaToolAction,
    #[serde(default)]
    pub gif_fps: Option<u32>,
    #[serde(default)]
    pub gif_width: Option<u32>,
    #[serde(default)]
    pub cover_timestamp_secs: Option<f64>,
    #[serde(default)]
    pub compress_crf: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaToolResult {
    pub output_path: String,
    pub action: MediaToolAction,
    pub size_bytes: u64,
}

#[allow(unused_mut)]
fn build_ffmpeg_command(ffmpeg_path: &Path) -> Command {
    let mut cmd = Command::new(ffmpeg_path);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub fn derive_tool_output_path(input: &Path, suffix: &str, ext: &str) -> PathBuf {
    let parent = input.parent().unwrap_or_else(|| Path::new("."));
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("output");
    let mut candidate = parent.join(format!("{stem}{suffix}.{ext}"));
    let mut counter = 1u32;
    while candidate.exists() {
        candidate = parent.join(format!("{stem}{suffix}_{counter}.{ext}"));
        counter += 1;
    }
    candidate
}

pub async fn run_media_tool(req: MediaToolRequest) -> Result<MediaToolResult, String> {
    let input = PathBuf::from(req.input_path.trim());
    if !input.is_file() {
        return Err("源文件不存在或已被移动".to_string());
    }
    let ffmpeg = crate::sidecar::find_ffmpeg()
        .ok_or_else(|| "未找到内置或系统 FFmpeg，无法执行媒体处理".to_string())?;

    let (output, args): (PathBuf, Vec<String>) = match req.action {
        MediaToolAction::CompatibleMp4 => {
            let out = derive_tool_output_path(&input, "_h264", "mp4");
            let args = vec![
                "-y".into(),
                "-i".into(),
                input.to_string_lossy().into_owned(),
                "-c:v".into(),
                "libx264".into(),
                "-preset".into(),
                "medium".into(),
                "-crf".into(),
                "20".into(),
                "-pix_fmt".into(),
                "yuv420p".into(),
                "-c:a".into(),
                "aac".into(),
                "-b:a".into(),
                "192k".into(),
                "-movflags".into(),
                "+faststart".into(),
                out.to_string_lossy().into_owned(),
            ];
            (out, args)
        }
        MediaToolAction::ToGif => {
            let fps = req.gif_fps.unwrap_or(12).clamp(5, 30);
            let width = req.gif_width.unwrap_or(480).clamp(160, 1280);
            let out = derive_tool_output_path(&input, "", "gif");
            let filter = format!(
                "fps={fps},scale={width}:-1:flags=lanczos,split[s0][s1];[s0]palettegen[p];[s1][p]paletteuse"
            );
            let args = vec![
                "-y".into(),
                "-i".into(),
                input.to_string_lossy().into_owned(),
                "-vf".into(),
                filter,
                "-loop".into(),
                "0".into(),
                out.to_string_lossy().into_owned(),
            ];
            (out, args)
        }
        MediaToolAction::ExtractCover => {
            let ts = req.cover_timestamp_secs.unwrap_or(1.0).max(0.0);
            let out = derive_tool_output_path(&input, "_cover", "jpg");
            let args = vec![
                "-y".into(),
                "-ss".into(),
                format!("{ts:.2}"),
                "-i".into(),
                input.to_string_lossy().into_owned(),
                "-vframes".into(),
                "1".into(),
                "-q:v".into(),
                "2".into(),
                out.to_string_lossy().into_owned(),
            ];
            (out, args)
        }
        MediaToolAction::CompressVideo => {
            let crf = req.compress_crf.unwrap_or(28).clamp(18, 38);
            let out = derive_tool_output_path(&input, "_compressed", "mp4");
            let args = vec![
                "-y".into(),
                "-i".into(),
                input.to_string_lossy().into_owned(),
                "-c:v".into(),
                "libx264".into(),
                "-preset".into(),
                "faster".into(),
                "-crf".into(),
                crf.to_string(),
                "-pix_fmt".into(),
                "yuv420p".into(),
                "-c:a".into(),
                "aac".into(),
                "-b:a".into(),
                "128k".into(),
                "-movflags".into(),
                "+faststart".into(),
                out.to_string_lossy().into_owned(),
            ];
            (out, args)
        }
    };

    let status = build_ffmpeg_command(&ffmpeg)
        .args(&args)
        .output()
        .await
        .map_err(|e| format!("启动 FFmpeg 失败: {e}"))?;

    if !status.status.success() {
        let stderr = String::from_utf8_lossy(&status.stderr);
        let tail: String = stderr
            .lines()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        let _ = tokio::fs::remove_file(&output).await;
        return Err(format!("FFmpeg 处理失败: {tail}"));
    }

    let size_bytes = tokio::fs::metadata(&output)
        .await
        .map(|m| m.len())
        .unwrap_or(0);

    Ok(MediaToolResult {
        output_path: output.to_string_lossy().into_owned(),
        action: req.action,
        size_bytes,
    })
}

/// Triggers an OS sleep or shutdown command when configured as post-queue action.
pub fn execute_post_queue_power_action(action: &str) -> Result<(), String> {
    match action.trim() {
        "" | "none" => Ok(()),
        "sleep" => {
            #[cfg(target_os = "macos")]
            {
                std::process::Command::new("pmset")
                    .arg("sleepnow")
                    .spawn()
                    .map_err(|e| format!("无法触发 macOS 休眠: {e}"))?;
                Ok(())
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("rundll32.exe")
                    .args(["powrprof.dll,SetSuspendState", "0,1,0"])
                    .spawn()
                    .map_err(|e| format!("无法触发 Windows 休眠: {e}"))?;
                Ok(())
            }
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("systemctl")
                    .arg("suspend")
                    .spawn()
                    .map_err(|e| format!("无法触发 Linux 休眠: {e}"))?;
                Ok(())
            }
        }
        "shutdown" => {
            #[cfg(target_os = "macos")]
            {
                std::process::Command::new("osascript")
                    .args(["-e", "tell app \"System Events\" to shut down"])
                    .spawn()
                    .map_err(|e| format!("无法触发 macOS 关机: {e}"))?;
                Ok(())
            }
            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("shutdown")
                    .args(["/s", "/t", "30"])
                    .spawn()
                    .map_err(|e| format!("无法触发 Windows 关机: {e}"))?;
                Ok(())
            }
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("systemctl")
                    .arg("poweroff")
                    .spawn()
                    .map_err(|e| format!("无法触发 Linux 关机: {e}"))?;
                Ok(())
            }
        }
        other => Err(format!("不支持的队列完成动作: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_unique_output_paths_for_media_tools() {
        let dir = std::env::temp_dir().join(format!("sd-tools-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("clip.webm");
        std::fs::write(&src, b"demo").unwrap();

        let mp4 = derive_tool_output_path(&src, "_h264", "mp4");
        assert!(mp4.ends_with("clip_h264.mp4"));
        std::fs::write(&mp4, b"x").unwrap();

        let mp4_second = derive_tool_output_path(&src, "_h264", "mp4");
        assert!(mp4_second.ends_with("clip_h264_1.mp4"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
