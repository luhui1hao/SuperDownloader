import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// Native iOS Share Extension running directly inside host apps (Xiaohongshu, X, Douyin, Safari).
///
/// Styled in SuperDownloader's warm editorial palette to match Android's `ShareReceiverActivity`
/// and the desktop app.
@objc(ShareViewController)
final class ShareViewController: UIViewController {
    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = SdColors.uiBackground

        extractSharedUrl { [weak self] sharedUrl in
            DispatchQueue.main.async {
                guard let self else { return }
                let rootView = ShareSheetView(
                    initialUrl: sharedUrl,
                    onClose: { [weak self] in
                        self?.extensionContext?.completeRequest(returningItems: nil)
                    }
                )
                let host = UIHostingController(rootView: rootView)
                host.view.backgroundColor = SdColors.uiBackground
                self.addChild(host)
                host.view.frame = self.view.bounds
                host.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
                self.view.addSubview(host.view)
                host.didMove(toParent: self)
            }
        }
    }

    private func extractSharedUrl(completion: @escaping (String?) -> Void) {
        guard let items = extensionContext?.inputItems as? [NSExtensionItem] else {
            completion(nil)
            return
        }

        for item in items {
            for provider in item.attachments ?? [] {
                if provider.hasItemConformingToTypeIdentifier(UTType.url.identifier) {
                    provider.loadItem(forTypeIdentifier: UTType.url.identifier) { data, _ in
                        if let url = data as? URL {
                            completion(url.absoluteString)
                        } else {
                            completion(nil)
                        }
                    }
                    return
                }
                if provider.hasItemConformingToTypeIdentifier(UTType.plainText.identifier) {
                    provider.loadItem(forTypeIdentifier: UTType.plainText.identifier) { data, _ in
                        if let text = data as? String {
                            completion(Self.firstHttpUrl(in: text) ?? text.trimmingCharacters(in: .whitespacesAndNewlines))
                        } else {
                            completion(nil)
                        }
                    }
                    return
                }
            }
        }
        completion(nil)
    }

    private static func firstHttpUrl(in text: String) -> String? {
        guard let detector = try? NSDataDetector(types: NSTextCheckingResult.CheckingType.link.rawValue) else {
            return nil
        }
        let range = NSRange(text.startIndex..<text.endIndex, in: text)
        return detector.firstMatch(in: text, options: [], range: range)?.url?.absoluteString
    }
}

private struct ShareSheetView: View {
    @StateObject private var coordinator = DownloadCoordinator()
    let initialUrl: String?
    let onClose: () -> Void

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                BrandLogoMark(size: 24)
                Text("SuperDownloader")
                    .font(.callout.weight(.semibold))
                    .tracking(-0.15)
                    .foregroundStyle(SdColors.foreground)

                Spacer()

                Button {
                    onClose()
                } label: {
                    Text("关闭")
                        .font(.caption.weight(.medium))
                        .foregroundStyle(SdColors.mutedForeground)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 6)
                        .background(SdColors.muted, in: Capsule())
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
            }
            .padding(.horizontal, SdMetrics.screenPadding)
            .padding(.vertical, 12)
            .background(SdColors.background)

            Rectangle()
                .fill(SdColors.border)
                .frame(height: 1)

            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    if initialUrl == nil || initialUrl?.isEmpty == true {
                        Text("分享内容中未找到有效链接")
                            .font(.subheadline)
                            .foregroundStyle(SdColors.mutedForeground)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.vertical, 12)
                    } else if coordinator.isParsing {
                        HStack(spacing: 12) {
                            ProgressView()
                                .tint(SdColors.primary)
                            Text("正在解析媒体链接…")
                                .font(.subheadline)
                                .foregroundStyle(SdColors.mutedForeground)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(16)
                        .background(
                            SdColors.card,
                            in: RoundedRectangle(cornerRadius: SdMetrics.cardRadius, style: .continuous)
                        )
                        .overlay(
                            RoundedRectangle(cornerRadius: SdMetrics.cardRadius, style: .continuous)
                                .strokeBorder(SdColors.border, lineWidth: 1)
                        )
                    } else if let error = coordinator.parseError {
                        Text(error)
                            .font(.subheadline)
                            .foregroundStyle(SdColors.destructive)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(14)
                            .background(
                                SdColors.destructiveSoft,
                                in: RoundedRectangle(cornerRadius: 16, style: .continuous)
                            )
                            .overlay(
                                RoundedRectangle(cornerRadius: 16, style: .continuous)
                                    .strokeBorder(SdColors.destructive.opacity(0.25), lineWidth: 1)
                            )
                    } else if let collection = coordinator.parsedCollection {
                        MediaCollectionCard(collection: collection)
                            .environmentObject(coordinator)
                    }

                    ForEach(coordinator.tasks) { task in
                        TaskRowCard(task: task) {
                            coordinator.cancel(taskId: task.id)
                        }
                    }
                }
                .padding(.horizontal, SdMetrics.screenPadding)
                .padding(.vertical, 14)
            }
            .background(SdColors.background)
        }
        .background(SdColors.background.ignoresSafeArea())
        .tint(SdColors.primary)
        .task {
            if let initialUrl, !initialUrl.isEmpty {
                await coordinator.parse(url: initialUrl)
            }
        }
    }
}
