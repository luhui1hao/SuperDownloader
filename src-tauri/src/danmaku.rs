use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct DanmakuEntry {
    pub time_secs: f64,
    pub mode: u8,
    pub font_size: u32,
    pub rgb_color: u32,
    pub text: String,
}

/// Parses Bilibili XML danmaku (`<d p="time,mode,size,color,...">text</d>`).
pub fn parse_bilibili_danmaku_xml(xml: &str) -> Vec<DanmakuEntry> {
    let mut entries = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<d ") {
        let after = &rest[start + 3..];
        let Some(tag_end) = after.find('>') else {
            break;
        };
        let attrs = &after[..tag_end];
        let body = &after[tag_end + 1..];
        let Some(close) = body.find("</d>") else {
            break;
        };
        let raw_text = unescape_xml(&body[..close]).trim().to_string();
        if let Some(p_val) = extract_attr(attrs, "p") {
            let parts: Vec<&str> = p_val.split(',').collect();
            if parts.len() >= 4 && !raw_text.is_empty() {
                if let (Ok(time_secs), Ok(mode), Ok(font_size), Ok(rgb_color)) = (
                    parts[0].trim().parse::<f64>(),
                    parts[1].trim().parse::<u8>(),
                    parts[2].trim().parse::<u32>(),
                    parts[3].trim().parse::<u32>(),
                ) {
                    entries.push(DanmakuEntry {
                        time_secs: time_secs.max(0.0),
                        mode,
                        font_size: font_size.clamp(16, 48),
                        rgb_color,
                        text: raw_text,
                    });
                }
            }
        }
        rest = &body[close + 4..];
    }
    entries.sort_by(|a, b| {
        a.time_secs
            .partial_cmp(&b.time_secs)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    entries
}

/// Converts parsed Bilibili danmaku entries into a standard `.ass` subtitle script.
pub fn danmaku_to_ass(entries: &[DanmakuEntry], title: &str, width: u32, height: u32) -> String {
    let mut out = String::with_capacity(entries.len() * 96 + 512);
    out.push_str("[Script Info]\n");
    out.push_str(&format!("Title: {}\n", title.replace(['\r', '\n'], " ")));
    out.push_str("ScriptType: v4.00+\n");
    out.push_str(&format!("PlayResX: {width}\n"));
    out.push_str(&format!("PlayResY: {height}\n"));
    out.push_str("Collisions: Normal\n\n");

    out.push_str("[V4+ Styles]\n");
    out.push_str("Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n");
    out.push_str("Style: Danmaku,PingFang SC,36,&H20FFFFFF,&H00FFFFFF,&H40000000,&H00000000,1,0,0,0,100,100,0,0,1,2,0,2,20,20,20,1\n\n");

    out.push_str("[Events]\n");
    out.push_str("Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");

    let lanes = 14usize;
    let lane_height = (height as f64 * 0.72) / lanes as f64;
    let mut lane_free_at = vec![0.0f64; lanes];

    for entry in entries {
        let start = entry.time_secs;
        let duration = match entry.mode {
            4 | 5 => 4.5,
            _ => 8.0,
        };
        let end = start + duration;
        let color_tag = rgb_to_ass_color(entry.rgb_color);
        let escaped_text = entry
            .text
            .replace('\\', "\\\\")
            .replace('{', "\\{")
            .replace('}', "\\}")
            .replace(['\r', '\n'], " ");

        let placement = match entry.mode {
            4 => format!("\\an2\\pos({},{})", width / 2, height.saturating_sub(48)),
            5 => format!("\\an8\\pos({},48)", width / 2),
            _ => {
                let mut chosen = 0usize;
                for (i, free_at) in lane_free_at.iter().enumerate() {
                    if *free_at <= start {
                        chosen = i;
                        break;
                    }
                    if *free_at < lane_free_at[chosen] {
                        chosen = i;
                    }
                }
                lane_free_at[chosen] = start + 2.2;
                let y = (36.0 + chosen as f64 * lane_height).round() as u32;
                let est_width = (entry.text.chars().count() as u32 * entry.font_size).max(80);
                format!(
                    "\\move({},{},-{},{})",
                    width + est_width / 2,
                    y,
                    est_width / 2,
                    y
                )
            }
        };

        out.push_str(&format!(
            "Dialogue: 0,{},{},Danmaku,,0,0,0,,{{{placement}{color_tag}}}{escaped_text}\n",
            format_ass_time(start),
            format_ass_time(end),
        ));
    }

    out
}

/// Downloads Bilibili danmaku XML for a given video URL (BV/av) and writes a sibling `.ass` file.
pub async fn download_bilibili_danmaku_for_video(
    webpage_url: &str,
    video_output_path: &Path,
    proxy: &str,
) -> Result<PathBuf, String> {
    let (vid, page) = sd_core::extractor::bilibili::parse_bilibili_id_and_page(webpage_url)
        .ok_or_else(|| "非 Bilibili 视频链接，无法拉取弹幕".to_string())?;
    let client = sd_core::transfer::build_http_client(
        proxy,
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36",
    )
    .map_err(|e| e.to_string())?;

    let view_url = match vid {
        sd_core::extractor::bilibili::BilibiliVideoId::Bvid(bvid) => {
            format!("https://api.bilibili.com/x/web-interface/view?bvid={bvid}")
        }
        sd_core::extractor::bilibili::BilibiliVideoId::Aid(aid) => {
            format!("https://api.bilibili.com/x/web-interface/view?aid={aid}")
        }
    };
    let view_json: serde_json::Value = client
        .get(&view_url)
        .header("Referer", "https://www.bilibili.com/")
        .send()
        .await
        .map_err(|e| format!("获取 B 站视频信息失败: {e}"))?
        .json()
        .await
        .map_err(|e| format!("解析 B 站视频信息失败: {e}"))?;

    let data = view_json
        .get("data")
        .ok_or_else(|| "B 站响应缺少 data 字段".to_string())?;
    let title = data
        .get("title")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("Bilibili Danmaku");
    let page_idx = page.unwrap_or(1) as usize;
    let cid = data
        .get("pages")
        .and_then(serde_json::Value::as_array)
        .and_then(|arr| arr.get(page_idx.saturating_sub(1)).or_else(|| arr.first()))
        .and_then(|p| p.get("cid"))
        .and_then(serde_json::Value::as_u64)
        .or_else(|| data.get("cid").and_then(serde_json::Value::as_u64))
        .ok_or_else(|| "未找到 B 站弹幕 cid".to_string())?;

    let xml_url = format!("https://api.bilibili.com/x/v1/dm/list.so?oid={cid}");
    let xml_text = client
        .get(&xml_url)
        .header("Referer", "https://www.bilibili.com/")
        .send()
        .await
        .map_err(|e| format!("下载 B 站弹幕失败: {e}"))?
        .text()
        .await
        .map_err(|e| format!("读取 B 站弹幕内容失败: {e}"))?;

    let entries = parse_bilibili_danmaku_xml(&xml_text);
    if entries.is_empty() {
        return Err("未解析到有效弹幕条目".to_string());
    }
    let ass = danmaku_to_ass(&entries, title, 1920, 1080);
    let ass_path = video_output_path.with_extension("ass");
    crate::atomic_file::write(&ass_path, ass.as_bytes())
        .map_err(|e| format!("写入 ASS 弹幕文件失败: {e}"))?;
    Ok(ass_path)
}

fn format_ass_time(secs: f64) -> String {
    let total_cs = (secs * 100.0).round() as u64;
    let cs = total_cs % 100;
    let total_s = total_cs / 100;
    let s = total_s % 60;
    let total_m = total_s / 60;
    let m = total_m % 60;
    let h = total_m / 60;
    format!("{h}:{m:02}:{s:02}.{cs:02}")
}

fn rgb_to_ass_color(rgb: u32) -> String {
    if rgb == 0xFFFFFF {
        return String::new();
    }
    let r = (rgb >> 16) & 0xFF;
    let g = (rgb >> 8) & 0xFF;
    let b = rgb & 0xFF;
    format!("\\c&H{b:02X}{g:02X}{r:02X}&")
}

fn extract_attr<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=\"");
    let pos = attrs.find(&needle)?;
    let rest = &attrs[pos + needle.len()..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn unescape_xml(raw: &str) -> String {
    raw.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_bilibili_xml_to_ass_subtitle() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?><i>
            <d p="12.5,1,25,16777215,1700000000,0,abc,1">前方高能 &amp; 打卡</d>
            <d p="3.25,5,25,16711680,1700000000,0,def,2">顶部红字</d>
        </i>"#;
        let entries = parse_bilibili_danmaku_xml(xml);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].text, "顶部红字");
        assert_eq!(entries[1].text, "前方高能 & 打卡");

        let ass = danmaku_to_ass(&entries, "测试视频", 1920, 1080);
        assert!(ass.contains("[V4+ Styles]"));
        assert!(ass.contains("0:00:03.25"));
        assert!(ass.contains("\\c&H0000FF&"));
        assert!(ass.contains("前方高能 & 打卡"));
    }
}
