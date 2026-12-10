import Foundation
import SwiftUI

struct MobileDownloadTask: Identifiable {
    let id: String
    let title: String
    let platform: String
    let kind: FfiMediaKind
    var downloadedBytes: UInt64 = 0
    var totalBytes: UInt64 = 0
    var speedBps: Double = 0
    var state: State = .downloading

    enum State: Equatable {
        case downloading
        case savingToPhotos
        case completed
        case failed(String)
        case cancelled
    }

    var progressFraction: Double {
        guard totalBytes > 0 else { return 0 }
        return min(1.0, Double(downloadedBytes) / Double(totalBytes))
    }
}

@MainActor
final class DownloadCoordinator: ObservableObject {
    @Published var inputUrl = ""
    @Published var pendingCookieSyncUri: String?
    @Published var parsedCollection: FfiMediaCollection?
    @Published var isParsing = false
    @Published var parseError: String?
    @Published var tasks: [MobileDownloadTask] = []
    @Published var proxy: String {
        didSet {
            IosPlatformBridge.sharedDefaults.set(proxy, forKey: "sd_proxy")
            Task { await client.setProxy(proxy: proxy) }
        }
    }
    @Published var cnDirectEnabled: Bool {
        didSet {
            IosPlatformBridge.sharedDefaults.set(cnDirectEnabled, forKey: "sd_cn_direct")
            Task {
                if cnDirectEnabled {
                    await client.setProxyRules(rules: client.builtinCnDirectRules())
                } else {
                    await client.setProxyRules(rules: [])
                }
            }
        }
    }

    private let bridge = IosPlatformBridge()
    private let client: SdClient
    let supportedPlatforms: [String]

    init() {
        let savedProxy = IosPlatformBridge.sharedDefaults.string(forKey: "sd_proxy") ?? ""
        let savedCnDirect = IosPlatformBridge.sharedDefaults.object(forKey: "sd_cn_direct") as? Bool ?? true
        self.proxy = savedProxy
        self.cnDirectEnabled = savedCnDirect
        self.client = SdClient(bridge: bridge)
        self.supportedPlatforms = self.client.supportedPlatforms()
        Task {
            if !savedProxy.isEmpty {
                await client.setProxy(proxy: savedProxy)
            }
            if savedCnDirect {
                await client.setProxyRules(rules: client.builtinCnDirectRules())
            }
        }
    }

    func parse(url raw: String) async {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }

        isParsing = true
        parseError = nil
        parsedCollection = nil
        defer { isParsing = false }

        do {
            let collection = try await client.parseUrl(url: trimmed)
            parsedCollection = collection
        } catch {
            parseError = Self.readableError(error)
        }
    }

    func downloadItem(
        _ item: FfiMediaItem,
        stream: FfiMediaStream,
        collection: FfiMediaCollection
    ) {
        let taskId = UUID().uuidString
        let label = collection.items.count > 1
            ? "\(collection.title) (#\(item.index))"
            : collection.title
        let entry = MobileDownloadTask(
            id: taskId,
            title: label,
            platform: collection.platform,
            kind: item.kind
        )
        tasks.insert(entry, at: 0)
        DownloadLiveActivityManager.shared.start(taskId: taskId, title: label, platform: collection.platform)

        Task {
            let tempDir = FileManager.default.temporaryDirectory
            let primaryPath = tempDir.appendingPathComponent("\(taskId).\(stream.ext)")

            let listener = ClosureProgressListener { [weak self] progress in
                Task { @MainActor in
                    guard let self,
                          let idx = self.tasks.firstIndex(where: { $0.id == progress.taskId }) else {
                        return
                    }
                    self.tasks[idx].downloadedBytes = progress.downloadedBytes
                    self.tasks[idx].totalBytes = progress.totalBytes
                    self.tasks[idx].speedBps = progress.bytesPerSecond
                    let frac = progress.totalBytes > 0
                        ? Double(progress.downloadedBytes) / Double(progress.totalBytes)
                        : 0.0
                    DownloadLiveActivityManager.shared.update(
                        taskId: progress.taskId,
                        progress: frac,
                        statusText: "正在下载",
                        speedText: progress.bytesPerSecond > 0
                            ? String(format: "%.1f MB/s", progress.bytesPerSecond / (1024 * 1024))
                            : ""
                    )
                }
            }

            do {
                _ = try await client.downloadStreamResumable(
                    taskId: taskId,
                    stream: stream,
                    outputPath: primaryPath.path,
                    listener: listener
                )

                updateTask(taskId) { $0.state = .savingToPhotos }

                switch item.kind {
                case .image:
                    try await PhotoLibrarySaver.saveImage(at: primaryPath)
                case .video:
                    try await PhotoLibrarySaver.saveVideo(at: primaryPath)
                case .audio:
                    let docs = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first
                        ?? tempDir
                    let audioDir = docs.appendingPathComponent("Audio", isDirectory: true)
                    try? FileManager.default.createDirectory(at: audioDir, withIntermediateDirectories: true)
                    let dest = audioDir.appendingPathComponent("\(taskId).\(stream.ext)")
                    try? FileManager.default.removeItem(at: dest)
                    try FileManager.default.copyItem(at: primaryPath, to: dest)
                case .livePhoto:
                    if let videoUrlString = item.livePhotoVideoUrl {
                        let companionStream = FfiMediaStream(
                            id: "live-video",
                            url: videoUrlString,
                            audioUrl: nil,
                            ext: "mov",
                            width: nil,
                            height: nil,
                            fps: nil,
                            filesize: nil,
                            duration: nil,
                            bitrate: nil,
                            label: nil,
                            vcodec: nil,
                            acodec: nil,
                            isHls: false,
                            httpHeaders: stream.httpHeaders
                        )
                        let videoPath = tempDir.appendingPathComponent("\(taskId)_live.mov")
                        _ = try await client.downloadStream(
                            taskId: "\(taskId)_live",
                            stream: companionStream,
                            outputPath: videoPath.path,
                            listener: nil
                        )
                        try await PhotoLibrarySaver.saveLivePhoto(imageUrl: primaryPath, videoUrl: videoPath)
                        try? FileManager.default.removeItem(at: videoPath)
                    } else {
                        try await PhotoLibrarySaver.saveImage(at: primaryPath)
                    }
                }

                try? FileManager.default.removeItem(at: primaryPath)
                updateTask(taskId) { $0.state = .completed }
                DownloadLiveActivityManager.shared.finish(taskId: taskId, finalStatus: "下载完成")
            } catch FfiError.Cancelled {
                try? FileManager.default.removeItem(at: primaryPath)
                updateTask(taskId) { $0.state = .cancelled }
                DownloadLiveActivityManager.shared.finish(taskId: taskId, finalStatus: "已取消")
            } catch {
                try? FileManager.default.removeItem(at: primaryPath)
                updateTask(taskId) { $0.state = .failed(Self.readableError(error)) }
                DownloadLiveActivityManager.shared.finish(taskId: taskId, finalStatus: "下载失败")
            }
        }
    }

    func downloadAllItems(from collection: FfiMediaCollection) {
        for item in collection.items {
            if let best = item.streams.first {
                downloadItem(item, stream: best, collection: collection)
            }
        }
    }

    func cancel(taskId: String) {
        Task { _ = await client.cancelTask(taskId: taskId) }
    }

    private func updateTask(_ id: String, mutate: (inout MobileDownloadTask) -> Void) {
        guard let idx = tasks.firstIndex(where: { $0.id == id }) else { return }
        mutate(&tasks[idx])
    }

    private static func readableError(_ error: Error) -> String {
        if let ffiError = error as? FfiError {
            switch ffiError {
            case .InvalidUrl(let reason): return reason
            case .Unsupported(let reason): return reason
            case .Network(let reason): return reason
            case .AuthRequired(let reason): return reason
            case .Parse(let reason): return reason
            case .Io(let reason): return reason
            case .Cancelled: return "已取消"
            }
        }
        return error.localizedDescription
    }
}

private final class ClosureProgressListener: FfiProgressListener, @unchecked Sendable {
    private let handler: (FfiDownloadProgress) -> Void

    init(handler: @escaping (FfiDownloadProgress) -> Void) {
        self.handler = handler
    }

    func onProgress(progress: FfiDownloadProgress) {
        handler(progress)
    }
}
