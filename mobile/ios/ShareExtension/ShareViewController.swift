import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// Native iOS Share Extension running directly inside host apps (Xiaohongshu, X, Douyin, Safari).
///
/// Because `sd-core` + SwiftUI carries no Flutter/JS runtime, memory stays well under iOS's
/// ~120MB Share Extension ceiling, enabling true in-place parsing and saving to Photos.
@objc(ShareViewController)
final class ShareViewController: UIViewController {
    override func viewDidLoad() {
        super.viewDidLoad()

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
                            completion(Self.firstHttpUrl(in: text))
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
        NavigationStack {
            Group {
                if coordinator.isParsing {
                    VStack(spacing: 12) {
                        ProgressView()
                        Text("正在解析媒体链接…")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                } else if let error = coordinator.parseError {
                    VStack(spacing: 12) {
                        Image(systemName: "exclamationmark.triangle.fill")
                            .font(.largeTitle)
                            .foregroundStyle(.orange)
                        Text(error)
                            .multilineTextAlignment(.center)
                            .padding(.horizontal)
                    }
                } else if let collection = coordinator.parsedCollection {
                    ScrollView {
                        VStack(spacing: 12) {
                            Text(collection.title)
                                .font(.headline)
                                .frame(maxWidth: .infinity, alignment: .leading)

                            if collection.items.count > 1 {
                                Button {
                                    coordinator.downloadAllItems(from: collection)
                                } label: {
                                    Label("一键下载全部 (\(collection.items.count) 项) 到相册", systemImage: "arrow.down.circle.fill")
                                        .frame(maxWidth: .infinity)
                                }
                                .buttonStyle(.borderedProminent)
                            }

                            ForEach(collection.items, id: \.index) { item in
                                if let best = item.streams.first {
                                    Button {
                                        coordinator.downloadItem(item, stream: best, collection: collection)
                                    } label: {
                                        HStack {
                                            Text(item.kind == .video ? "下载视频 #\(item.index)" : "下载图片 #\(item.index)")
                                            Spacer()
                                            Text(best.label ?? best.ext.uppercased())
                                                .foregroundStyle(.secondary)
                                        }
                                    }
                                    .buttonStyle(.bordered)
                                }
                            }

                            if !coordinator.tasks.isEmpty {
                                Divider()
                                ForEach(coordinator.tasks) { task in
                                    HStack {
                                        Text(task.title).lineLimit(1)
                                        Spacer()
                                        switch task.state {
                                        case .downloading:
                                            Text("\(Int(task.progressFraction * 100))%")
                                        case .savingToPhotos:
                                            Text("入相册…")
                                        case .completed:
                                            Image(systemName: "checkmark.circle.fill").foregroundStyle(.green)
                                        case .failed(let msg):
                                            Text(msg).foregroundStyle(.red).lineLimit(1)
                                        case .cancelled:
                                            Text("已取消")
                                        }
                                    }
                                    .font(.caption)
                                }
                            }
                        }
                        .padding()
                    }
                } else {
                    Text("未检测到有效链接")
                        .foregroundStyle(.secondary)
                }
            }
            .navigationTitle("SuperDownloader")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("关闭", action: onClose)
                }
            }
        }
        .task {
            if let initialUrl {
                await coordinator.parse(url: initialUrl)
            }
        }
    }
}
