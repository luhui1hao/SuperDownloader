use crate::config::AppConfig;
use std::process::Stdio;
use tokio::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn send_notification_if_enabled(title: &str, body: &str) {
    if !AppConfig::load().notify_on_complete {
        return;
    }
    let clean_title = sanitize_notification_text(title, 64);
    let clean_body = sanitize_notification_text(body, 140);
    if clean_title.is_empty() && clean_body.is_empty() {
        return;
    }

    tauri::async_runtime::spawn(async move {
        dispatch_os_notification(&clean_title, &clean_body).await;
    });
}

fn sanitize_notification_text(raw: &str, max_chars: usize) -> String {
    let cleaned: String = raw
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut result: String = collapsed.chars().take(max_chars).collect();
    if collapsed.chars().count() > max_chars {
        result.push('…');
    }
    result
}

#[cfg(target_os = "macos")]
fn escape_applescript_string(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(windows)]
fn escape_xml_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(target_os = "macos")]
async fn dispatch_os_notification(title: &str, body: &str) {
    let script = format!(
        "display notification \"{}\" with title \"SuperDownloader\" subtitle \"{}\"",
        escape_applescript_string(body),
        escape_applescript_string(title),
    );
    let _ = Command::new("osascript")
        .args(["-e", &script])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;
}

#[cfg(windows)]
async fn dispatch_os_notification(title: &str, body: &str) {
    let xml = format!(
        "<toast><visual><binding template='ToastGeneric'><text>{}</text><text>{}</text></binding></visual></toast>",
        escape_xml_text(&format!("SuperDownloader · {title}")),
        escape_xml_text(body),
    );
    let script = format!(
        "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null; \
         [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] > $null; \
         $xml = New-Object Windows.Data.Xml.Dom.XmlDocument; \
         $xml.LoadXml(\"{}\"); \
         $toast = [Windows.UI.Notifications.ToastNotification]::new($xml); \
         [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('com.luhui.super-downloader').Show($toast);",
        xml.replace('"', "`\"")
    );
    let mut command = Command::new("powershell");
    command.creation_flags(CREATE_NO_WINDOW);
    let _ = command
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;
}

#[cfg(all(unix, not(target_os = "macos")))]
async fn dispatch_os_notification(title: &str, body: &str) {
    let _ = Command::new("notify-send")
        .args([&format!("SuperDownloader · {title}"), body])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_and_truncates_notification_text() {
        assert_eq!(
            sanitize_notification_text("Hello\n\t\"World\"   Test", 40),
            "Hello \"World\" Test"
        );
        assert_eq!(sanitize_notification_text("abcdefghij", 5), "abcde…");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn escapes_applescript_quotes_and_backslashes() {
        assert_eq!(
            escape_applescript_string("a\\b \"c\""),
            "a\\\\b \\\"c\\\""
        );
    }
}
