import SwiftUI

struct ContentView: View {
    @EnvironmentObject private var coordinator: DownloadCoordinator
    @State private var inputUrl = ""

    var body: some View {
        TabView {
            ParseTabView(inputUrl: $inputUrl)
                .tabItem {
                    Label("解析", systemImage: "link.badge.plus")
                }

            DownloadsTabView()
                .tabItem {
                    Label("任务", systemImage: "arrow.down.circle")
                }
                .badge(activeDownloadCount)

            SettingsTabView()
                .tabItem {
                    Label("账号与设置", systemImage: "person.crop.circle")
                }
        }
    }

    private var activeDownloadCount: Int {
        coordinator.tasks.filter {
            if case .downloading = $0.state { return true }
            if case .savingToPhotos = $0.state { return true }
            return false
        }.count
    }
}

private struct ParseTabView: View {
    @EnvironmentObject private var coordinator: DownloadCoordinator
    @Binding var inputUrl: String

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 16) {
                    VStack(alignment: .leading, spacing: 10) {
                        TextField("粘贴视频或图文链接（X / 小红书 / 抖音 / Reddit / 知乎）", text: $inputUrl)
                            .textFieldStyle(.roundedBorder)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .keyboardType(.URL)

                        HStack(spacing: 12) {
                            // Native iOS 16+ PasteButton avoids system clipboard permission alerts.
                            PasteButton(payloadType: String.self) { strings in
                                if let first = strings.first {
                                    inputUrl = first
                                    Task { await coordinator.parse(url: first) }
                                }
                            }
                            .buttonBorderShape(.roundedRectangle)

                            Button {
                                Task { await coordinator.parse(url: inputUrl) }
                            } label: {
                                if coordinator.isParsing {
                                    ProgressView()
                                        .frame(maxWidth: .infinity)
                                } else {
                                    Text("解析链接")
                                        .frame(maxWidth: .infinity)
                                }
                            }
                            .buttonStyle(.borderedProminent)
                            .disabled(inputUrl.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || coordinator.isParsing)
                        }
                    }

                    if let error = coordinator.parseError {
                        Label(error, systemImage: "exclamationmark.triangle.fill")
                            .font(.subheadline)
                            .foregroundStyle(.red)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding()
                            .background(Color.red.opacity(0.08), in: RoundedRectangle(cornerRadius: 12))
                    }

                    if let collection = coordinator.parsedCollection {
                        MediaCollectionCard(collection: collection)
                    }
                }
                .padding()
            }
            .navigationTitle("SuperDownloader")
        }
    }
}

struct MediaCollectionCard: View {
    @EnvironmentObject private var coordinator: DownloadCoordinator
    let collection: FfiMediaCollection

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .top, spacing: 12) {
                if let thumb = collection.thumbnail, let thumbUrl = URL(string: thumb) {
                    AsyncImage(url: thumbUrl) { image in
                        image.resizable().scaledToFill()
                    } placeholder: {
                        Color.secondary.opacity(0.15)
                    }
                    .frame(width: 72, height: 72)
                    .clipShape(RoundedRectangle(cornerRadius: 10))
                }

                VStack(alignment: .leading, spacing: 4) {
                    Text(collection.title)
                        .font(.headline)
                        .lineLimit(2)
                    HStack(spacing: 8) {
                        Text(collection.platform.uppercased())
                            .font(.caption2.bold())
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2)
                            .background(Color.accentColor.opacity(0.15), in: Capsule())
                        if let author = collection.author {
                            Text(author)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        Text("\(collection.items.count) 项")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
            }

            if collection.items.count > 1 {
                Button {
                    coordinator.downloadAllItems(from: collection)
                } label: {
                    Label("下载全部 (\(collection.items.count) 项) 并存入相册", systemImage: "square.and.arrow.down.on.square")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
            }

            ForEach(collection.items, id: \.index) { item in
                VStack(alignment: .leading, spacing: 8) {
                    HStack {
                        Text(itemTitle(item))
                            .font(.subheadline.weight(.medium))
                        Spacer()
                        if item.kind == .livePhoto {
                            Label("实况图", systemImage: "livephoto")
                                .font(.caption)
                                .foregroundStyle(.orange)
                        }
                    }

                    ForEach(item.streams, id: \.id) { stream in
                        Button {
                            coordinator.downloadItem(item, stream: stream, collection: collection)
                        } label: {
                            HStack {
                                Image(systemName: item.kind == .video ? "film" : "photo")
                                Text(streamDescription(stream))
                                Spacer()
                                Image(systemName: "arrow.down.to.line")
                            }
                            .font(.subheadline)
                        }
                        .buttonStyle(.bordered)
                    }
                }
                .padding(.top, 4)
            }
        }
        .padding()
        .background(Color(.secondarySystemBackground), in: RoundedRectangle(cornerRadius: 16))
    }

    private func itemTitle(_ item: FfiMediaItem) -> String {
        switch item.kind {
        case .video: return "视频 #\(item.index)"
        case .image: return "图片 #\(item.index)"
        case .livePhoto: return "实况图 #\(item.index)"
        }
    }

    private func streamDescription(_ stream: FfiMediaStream) -> String {
        var parts: [String] = []
        if let label = stream.label { parts.append(label) }
        if let w = stream.width, let h = stream.height { parts.append("\(w)×\(h)") }
        parts.append(stream.ext.uppercased())
        if stream.isHls { parts.append("HLS") }
        return parts.joined(separator: " · ")
    }
}

private struct DownloadsTabView: View {
    @EnvironmentObject private var coordinator: DownloadCoordinator

    var body: some View {
        NavigationStack {
            List {
                if coordinator.tasks.isEmpty {
                    ContentUnavailableView(
                        "暂无下载任务",
                        systemImage: "arrow.down.circle",
                        description: Text("粘贴链接或从其他 App 分享即可直接下载到相册")
                    )
                } else {
                    ForEach(coordinator.tasks) { task in
                        VStack(alignment: .leading, spacing: 6) {
                            HStack {
                                Text(task.title)
                                    .font(.subheadline.weight(.medium))
                                    .lineLimit(1)
                                Spacer()
                                statusBadge(for: task)
                            }
                            if case .downloading = task.state {
                                ProgressView(value: task.progressFraction)
                                HStack {
                                    Text(formatBytes(task.downloadedBytes))
                                    Spacer()
                                    Button("取消", role: .destructive) {
                                        coordinator.cancel(taskId: task.id)
                                    }
                                    .font(.caption)
                                }
                                .font(.caption)
                                .foregroundStyle(.secondary)
                            }
                        }
                        .padding(.vertical, 4)
                    }
                }
            }
            .navigationTitle("下载任务")
        }
    }

    @ViewBuilder
    private func statusBadge(for task: MobileDownloadTask) -> some View {
        switch task.state {
        case .downloading:
            Text("\(Int(task.progressFraction * 100))%")
                .font(.caption.monospacedDigit())
                .foregroundStyle(.blue)
        case .savingToPhotos:
            Text("写入相册…")
                .font(.caption)
                .foregroundStyle(.orange)
        case .completed:
            Label("已入相册", systemImage: "checkmark.circle.fill")
                .font(.caption)
                .foregroundStyle(.green)
        case .cancelled:
            Text("已取消")
                .font(.caption)
                .foregroundStyle(.secondary)
        case .failed(let message):
            Text(message)
                .font(.caption)
                .foregroundStyle(.red)
                .lineLimit(1)
        }
    }

    private func formatBytes(_ bytes: UInt64) -> String {
        ByteCountFormatter.string(fromByteCount: Int64(bytes), countStyle: .file)
    }
}

private struct SettingsTabView: View {
    @EnvironmentObject private var coordinator: DownloadCoordinator
    @State private var loginTarget: LoginSite?

    var body: some View {
        NavigationStack {
            Form {
                Section("内置浏览器登录（同步 Cookie 给下载核心）") {
                    ForEach(LoginSite.allCases) { site in
                        Button {
                            loginTarget = site
                        } label: {
                            HStack {
                                Text(site.displayName)
                                Spacer()
                                Image(systemName: "safari")
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }

                Section("网络代理") {
                    TextField("例如 http://127.0.0.1:7890 或 socks5://...", text: $coordinator.proxy)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                }
            }
            .navigationTitle("账号与设置")
            .sheet(item: $loginTarget) { site in
                WebLoginSheet(site: site)
            }
        }
    }
}
