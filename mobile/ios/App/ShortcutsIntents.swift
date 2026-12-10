import AppIntents
import Foundation

@available(iOS 16.0, *)
struct DownloadMediaIntent: AppIntent {
    static var title: LocalizedStringResource = "使用 SuperDownloader 下载链接"
    static var description = IntentDescription("解析并直接下载视频、图片或音频到系统相册。")
    static var openAppWhenRun: Bool = true

    @Parameter(title: "媒体链接")
    var mediaUrl: String

    @MainActor
    func perform() async throws -> some IntentResult & ProvidesDialog {
        let trimmed = mediaUrl.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            return .result(dialog: "请提供有效的媒体链接。")
        }
        IosPlatformBridge.sharedDefaults.set(trimmed, forKey: "sd_pending_shortcut_url")
        NotificationCenter.default.post(
            name: Notification.Name("SuperDownloaderShortcutUrlReceived"),
            object: trimmed
        )
        return .result(dialog: "已将链接发送至 SuperDownloader 开始解析。")
    }
}

@available(iOS 16.0, *)
struct SuperDownloaderShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: DownloadMediaIntent(),
            phrases: [
                "用 \(.applicationName) 下载视频",
                "Download with \(.applicationName)"
            ],
            shortTitle: "下载媒体",
            systemImageName: "arrow.down.circle.fill"
        )
    }
}
