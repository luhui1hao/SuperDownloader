use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarkdownArchiveInput {
    pub title: String,
    pub source_url: String,
    pub platform: Option<String>,
    pub author: Option<String>,
    pub description: Option<String>,
    pub published_at: Option<String>,
    pub media_files: Vec<String>,
    pub target_dir: String,
}

pub fn render_markdown_archive(input: &MarkdownArchiveInput, archived_at_unix: u64) -> String {
    let mut out = String::new();
    out.push_str("---\n");
    out.push_str(&format!("title: \"{}\"\n", escape_yaml(&input.title)));
    if let Some(author) = input.author.as_deref().filter(|s| !s.trim().is_empty()) {
        out.push_str(&format!("author: \"{}\"\n", escape_yaml(author)));
    }
    if let Some(platform) = input.platform.as_deref().filter(|s| !s.trim().is_empty()) {
        out.push_str(&format!("platform: \"{}\"\n", escape_yaml(platform)));
    }
    out.push_str(&format!("source: \"{}\"\n", escape_yaml(&input.source_url)));
    if let Some(pub_at) = input.published_at.as_deref().filter(|s| !s.trim().is_empty()) {
        out.push_str(&format!("published_at: \"{}\"\n", escape_yaml(pub_at)));
    }
    out.push_str(&format!("archived_at: {archived_at_unix}\n"));
    out.push_str("---\n\n");

    out.push_str(&format!("# {}\n\n", input.title.trim()));
    if let Some(author) = input.author.as_deref().filter(|s| !s.trim().is_empty()) {
        out.push_str(&format!("> 作者：{author}  \n"));
    }
    out.push_str(&format!("> 原文链接：{}\n\n", input.source_url));

    if let Some(desc) = input.description.as_deref().filter(|s| !s.trim().is_empty()) {
        out.push_str("## 正文内容\n\n");
        out.push_str(desc.trim());
        out.push_str("\n\n");
    }

    if !input.media_files.is_empty() {
        out.push_str("## 本地媒体附件\n\n");
        let base_dir = Path::new(&input.target_dir);
        for file in &input.media_files {
            let path = Path::new(file);
            let rel = path
                .strip_prefix(base_dir)
                .ok()
                .and_then(|p| p.to_str())
                .or_else(|| path.file_name().and_then(|n| n.to_str()))
                .unwrap_or(file);
            let encoded = rel.replace('\\', "/").replace(' ', "%20");
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif" | "avif") {
                out.push_str(&format!("![{}]({})\n\n", rel, encoded));
            } else {
                out.push_str(&format!("- [{}]({})\n", rel, encoded));
            }
        }
    }

    out
}

pub fn write_markdown_archive(input: &MarkdownArchiveInput) -> Result<PathBuf, String> {
    let dir = PathBuf::from(&input.target_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("无法创建归档目录: {e}"))?;
    let safe_stem = sanitize_filename(&input.title);
    let mut md_path = dir.join(format!("{safe_stem}.md"));
    let mut idx = 1u32;
    while md_path.exists() {
        md_path = dir.join(format!("{safe_stem}_{idx}.md"));
        idx += 1;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let content = render_markdown_archive(input, now);
    crate::atomic_file::write(&md_path, content.as_bytes())
        .map_err(|e| format!("写入 Markdown 归档失败: {e}"))?;
    Ok(md_path)
}

fn escape_yaml(raw: &str) -> String {
    raw.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], " ")
}

fn sanitize_filename(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .take(80)
        .collect();
    let trimmed = cleaned.trim_matches(['.', ' ', '_']);
    if trimmed.is_empty() {
        "archive".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_markdown_archive_with_frontmatter_and_relative_links() {
        let input = MarkdownArchiveInput {
            title: "小红书咖啡拉花教程".to_string(),
            source_url: "https://www.xiaohongshu.com/explore/abc123".to_string(),
            platform: Some("xiaohongshu".to_string()),
            author: Some("咖啡师阿明".to_string()),
            description: Some("第一步：打发奶泡到 60 度。".to_string()),
            published_at: Some("2026-12-09".to_string()),
            media_files: vec![
                "/tmp/dl/photo 1.jpg".to_string(),
                "/tmp/dl/demo.mp4".to_string(),
            ],
            target_dir: "/tmp/dl".to_string(),
        };

        let md = render_markdown_archive(&input, 1765270000);
        assert!(md.contains("platform: \"xiaohongshu\""));
        assert!(md.contains("author: \"咖啡师阿明\""));
        assert!(md.contains("![photo 1.jpg](photo%201.jpg)"));
        assert!(md.contains("- [demo.mp4](demo.mp4)"));
    }
}
