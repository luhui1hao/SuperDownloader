import SwiftUI
import UIKit

// MARK: - Platform Metadata

struct PlatformMeta: Equatable {
    let label: String
    let badgeBg: Color
    let badgeFg: Color
    let needsDarkBorder: Bool

    init(label: String, badgeBg: Color, badgeFg: Color, needsDarkBorder: Bool = false) {
        self.label = label
        self.badgeBg = badgeBg
        self.badgeFg = badgeFg
        self.needsDarkBorder = needsDarkBorder
    }

    static func detect(from platformOrUrl: String) -> PlatformMeta? {
        let lower = platformOrUrl.lowercased()
        if lower.contains("douyin") {
            return PlatformMeta(
                label: "抖音",
                badgeBg: SdColors.hex(0x1F1D1A),
                badgeFg: .white,
                needsDarkBorder: true
            )
        }
        if lower.contains("xiaohongshu") || lower.contains("xhslink") {
            return PlatformMeta(label: "小红书", badgeBg: SdColors.hex(0xFF2442), badgeFg: .white)
        }
        if lower.contains("twitter") || lower.contains("x.com") || lower == "x" {
            return PlatformMeta(
                label: "X",
                badgeBg: SdColors.hex(0x18181B),
                badgeFg: .white,
                needsDarkBorder: true
            )
        }
        if lower.contains("instagram") || lower.contains("instagr.am") {
            return PlatformMeta(label: "Instagram", badgeBg: SdColors.hex(0xE1306C), badgeFg: .white)
        }
        if lower.contains("reddit") || lower.contains("redd.it") {
            return PlatformMeta(label: "Reddit", badgeBg: SdColors.hex(0xFF4500), badgeFg: .white)
        }
        if lower.contains("zhihu") {
            return PlatformMeta(label: "知乎", badgeBg: SdColors.hex(0x0066FF), badgeFg: .white)
        }
        if lower == "direct" {
            return PlatformMeta(label: "直链媒体", badgeBg: SdColors.hex(0x2F7A52), badgeFg: .white)
        }
        return nil
    }
}

// MARK: - Brand & Badges

struct BrandLogoMark: View {
    var size: CGFloat = 30

    var body: some View {
        Image("BrandLogo")
            .resizable()
            .scaledToFill()
            .frame(width: size, height: size)
            .clipShape(RoundedRectangle(cornerRadius: size * 0.27, style: .continuous))
            .accessibilityLabel("SuperDownloader")
    }
}

struct PlatformPill: View {
    @Environment(\.colorScheme) private var colorScheme
    let meta: PlatformMeta

    var body: some View {
        Text(meta.label)
            .font(.caption2.weight(.semibold))
            .foregroundStyle(meta.badgeFg)
            .lineLimit(1)
            .padding(.horizontal, 9)
            .padding(.vertical, 3.5)
            .background(meta.badgeBg, in: Capsule())
            .overlay {
                if meta.needsDarkBorder && colorScheme == .dark {
                    Capsule()
                        .strokeBorder(SdColors.border, lineWidth: 1)
                }
            }
    }
}

struct StatusPill: View {
    let text: String
    let bg: Color
    let fg: Color

    var body: some View {
        Text(text)
            .font(.caption2.weight(.medium))
            .monospacedDigit()
            .foregroundStyle(fg)
            .lineLimit(1)
            .padding(.horizontal, 9)
            .padding(.vertical, 4)
            .background(bg, in: Capsule())
    }
}

// MARK: - Floating Pill URL Input Bar

/// Desktop- and Android-matched warm editorial floating pill URL bar with live platform
/// detection, one-tap paste-and-parse chip, and terracotta submit CTA.
struct UrlPillInputBar: View {
    @Environment(\.colorScheme) private var colorScheme
    @Binding var text: String
    let isParsing: Bool
    let onPasteAndParse: () -> Void
    let onSubmit: () -> Void

    private var trimmedIsEmpty: Bool {
        text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    private var detectedPlatform: PlatformMeta? {
        PlatformMeta.detect(from: text)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .center, spacing: 8) {
                TextField(
                    "",
                    text: $text,
                    prompt: Text("粘贴链接或抖音 / 小红书分享口令…")
                        .foregroundColor(SdColors.mutedForeground.opacity(0.78)),
                    axis: .vertical
                )
                .font(.subheadline)
                .foregroundStyle(SdColors.foreground)
                .tint(SdColors.primary)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .keyboardType(.URL)
                .submitLabel(.go)
                .lineLimit(1...3)
                .onSubmit {
                    if !trimmedIsEmpty && !isParsing {
                        onSubmit()
                    }
                }
                .frame(minHeight: 36, alignment: .center)

                if !text.isEmpty && !isParsing {
                    Button {
                        text = ""
                    } label: {
                        Image(systemName: "xmark")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(SdColors.mutedForeground)
                            .frame(width: 32, height: 32)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("清空")
                }

                Button {
                    SdHaptics.light()
                    onSubmit()
                } label: {
                    ZStack {
                        if isParsing {
                            ProgressView()
                                .tint(SdColors.primary)
                                .scaleEffect(0.85)
                        } else {
                            Image(systemName: "arrow.right")
                                .font(.body.weight(.semibold))
                                .foregroundStyle(trimmedIsEmpty ? SdColors.mutedForeground : SdColors.primaryForeground)
                        }
                    }
                    .frame(width: 42, height: 42)
                    .background(
                        (!trimmedIsEmpty && !isParsing) ? SdColors.primary : SdColors.secondary,
                        in: RoundedRectangle(cornerRadius: SdMetrics.controlRadius, style: .continuous)
                    )
                }
                .buttonStyle(.plain)
                .disabled(trimmedIsEmpty || isParsing)
                .accessibilityLabel("解析链接")
            }

            HStack(alignment: .center, spacing: 8) {
                if let detected = detectedPlatform {
                    PlatformPill(meta: detected)
                        .transition(.opacity.combined(with: .scale(scale: 0.94)))
                } else {
                    Text("支持 抖音 · 小红书 · X · Reddit · 知乎")
                        .font(.caption2)
                        .foregroundStyle(SdColors.mutedForeground)
                        .lineLimit(1)
                        .minimumScaleFactor(0.85)
                }

                Spacer(minLength: 8)

                Button {
                    SdHaptics.light()
                    onPasteAndParse()
                } label: {
                    Text("粘贴并解析")
                        .font(.caption2.weight(.medium))
                        .foregroundStyle(SdColors.foreground)
                        .padding(.horizontal, 11)
                        .padding(.vertical, 6)
                        .background(SdColors.muted, in: Capsule())
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .disabled(isParsing)
                .opacity(isParsing ? 0.55 : 1)
            }
            .animation(.easeOut(duration: 0.18), value: detectedPlatform)
        }
        .padding(.leading, 16)
        .padding(.trailing, 10)
        .padding(.top, 12)
        .padding(.bottom, 10)
        .background(
            SdColors.card,
            in: RoundedRectangle(cornerRadius: SdMetrics.heroCardRadius, style: .continuous)
        )
        .overlay(
            RoundedRectangle(cornerRadius: SdMetrics.heroCardRadius, style: .continuous)
                .strokeBorder(SdColors.border, lineWidth: 1)
        )
        .shadow(
            color: colorScheme == .dark ? .clear : Color.black.opacity(0.045),
            radius: 6,
            x: 0,
            y: 2
        )
    }
}

// MARK: - Remote Thumbnail (with Referer support for XHS/CDN)

struct RemoteThumbnailView: View {
    let urlString: String?
    let isVideo: Bool
    var itemCount: Int = 1

    @State private var loadedImage: UIImage?

    var body: some View {
        SdColors.muted
            .overlay {
                if let loadedImage {
                    Image(uiImage: loadedImage)
                        .resizable()
                        .scaledToFill()
                } else {
                    Circle()
                        .fill(SdColors.primarySoft)
                        .frame(width: 34, height: 34)
                        .overlay {
                            Image(systemName: isVideo ? "play.fill" : "photo")
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(SdColors.primary)
                        }
                }
            }
            .clipped()
            .overlay {
                if isVideo && loadedImage != nil {
                    Circle()
                        .fill(Color.black.opacity(0.55))
                        .frame(width: 30, height: 30)
                        .overlay {
                            Image(systemName: "play.fill")
                                .font(.caption.weight(.bold))
                                .foregroundStyle(.white)
                                .offset(x: 1)
                        }
                }
            }
            .overlay(alignment: .bottomTrailing) {
                if itemCount > 1 {
                    Text("\(itemCount) 项")
                        .font(.system(size: 10, weight: .semibold))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 5)
                        .padding(.vertical, 2)
                        .background(
                            Color.black.opacity(0.65),
                            in: RoundedRectangle(cornerRadius: 6, style: .continuous)
                        )
                        .padding(5)
                }
            }
            .clipShape(RoundedRectangle(cornerRadius: SdMetrics.controlRadius, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: SdMetrics.controlRadius, style: .continuous)
                    .strokeBorder(SdColors.border, lineWidth: 1)
            )
            .task(id: urlString) {
                loadedImage = nil
                guard let raw = urlString, !raw.isEmpty, let url = URL(string: raw) else { return }
                var request = URLRequest(url: url, timeoutInterval: 8)
                request.setValue("Mozilla/5.0", forHTTPHeaderField: "User-Agent")
                if raw.contains("xhscdn") {
                    request.setValue("https://www.xiaohongshu.com/", forHTTPHeaderField: "Referer")
                }
                if let (data, _) = try? await URLSession.shared.data(for: request),
                   let image = UIImage(data: data) {
                    loadedImage = image
                }
            }
    }
}

// MARK: - Media Preview Card

/// Editorial media preview card with thumbnail, platform pill, bold terracotta CTA,
/// and collapsible quality/item picker. Shared between Main App and Share Extension.
struct MediaCollectionCard: View {
    @EnvironmentObject private var coordinator: DownloadCoordinator
    @Environment(\.colorScheme) private var colorScheme
    let collection: FfiMediaCollection

    @State private var isExpanded = false

    private var firstItem: FfiMediaItem? { collection.items.first }
    private var firstStream: FfiMediaStream? { firstItem?.streams.first }
    private var isMulti: Bool { collection.items.count > 1 }
    private var totalStreams: Int { collection.items.reduce(0) { $0 + $1.streams.count } }

    private var platformMeta: PlatformMeta {
        PlatformMeta.detect(from: collection.platform)
            ?? PlatformMeta(
                label: collection.platform.uppercased(),
                badgeBg: SdColors.secondary,
                badgeFg: SdColors.foreground
            )
    }

    private var subtitleText: String {
        var parts: [String] = []
        if let author = collection.author, !author.isEmpty {
            parts.append("@\(author)")
        }
        if isMulti {
            parts.append("共 \(collection.items.count) 项媒体")
        } else if let firstStream {
            parts.append(SdFormatters.streamSummary(firstStream))
        }
        return parts.joined(separator: " · ")
    }

    private var primaryCtaTitle: String {
        if isMulti {
            return "下载全部 (\(collection.items.count) 项) 到相册"
        }
        if firstItem?.kind == .video {
            return "下载最高画质到相册"
        }
        return "保存原图到相册"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(alignment: .top, spacing: 14) {
                RemoteThumbnailView(
                    urlString: collection.thumbnail ?? firstItem?.thumbnail,
                    isVideo: firstItem?.kind == .video,
                    itemCount: collection.items.count
                )
                .frame(width: 96, height: 74)

                VStack(alignment: .leading, spacing: 6) {
                    HStack(spacing: 6) {
                        PlatformPill(meta: platformMeta)
                        if firstItem?.kind == .livePhoto {
                            StatusPill(text: "实况图", bg: SdColors.warningSoft, fg: SdColors.warning)
                        }
                    }

                    Text(collection.title)
                        .font(.callout.weight(.semibold))
                        .foregroundStyle(SdColors.foreground)
                        .lineLimit(2)
                        .fixedSize(horizontal: false, vertical: true)

                    if !subtitleText.isEmpty {
                        Text(subtitleText)
                            .font(.caption)
                            .foregroundStyle(SdColors.mutedForeground)
                            .lineLimit(1)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }

            Button {
                SdHaptics.light()
                if isMulti {
                    coordinator.downloadAllItems(from: collection)
                } else if let firstItem, let firstStream {
                    coordinator.downloadItem(firstItem, stream: firstStream, collection: collection)
                }
            } label: {
                Text(primaryCtaTitle)
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(SdColors.primaryForeground)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 13)
                    .background(
                        SdColors.primary,
                        in: RoundedRectangle(cornerRadius: SdMetrics.controlRadius, style: .continuous)
                    )
            }
            .buttonStyle(SdPressScaleButtonStyle())

            if isMulti || totalStreams > 1 {
                VStack(alignment: .leading, spacing: 0) {
                    Button {
                        withAnimation(.easeOut(duration: 0.22)) {
                            isExpanded.toggle()
                        }
                    } label: {
                        HStack(spacing: 4) {
                            Text(isMulti ? "选择单项媒体 (\(collection.items.count))" : "更多画质选项 (\(totalStreams))")
                                .font(.caption.weight(.medium))
                                .foregroundStyle(SdColors.mutedForeground)
                            Image(systemName: isExpanded ? "chevron.up" : "chevron.down")
                                .font(.caption2.weight(.semibold))
                                .foregroundStyle(SdColors.mutedForeground)
                        }
                        .padding(.vertical, 4)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)

                    if isExpanded {
                        VStack(spacing: 8) {
                            Rectangle()
                                .fill(SdColors.border)
                                .frame(height: 1)
                                .padding(.top, 8)
                                .padding(.bottom, 2)

                            ForEach(collection.items, id: \.index) { item in
                                ForEach(item.streams, id: \.id) { stream in
                                    streamOptionRow(item: item, stream: stream)
                                }
                            }
                        }
                        .transition(.opacity.combined(with: .move(edge: .top)))
                    }
                }
            }
        }
        .padding(16)
        .background(
            SdColors.card,
            in: RoundedRectangle(cornerRadius: SdMetrics.heroCardRadius, style: .continuous)
        )
        .overlay(
            RoundedRectangle(cornerRadius: SdMetrics.heroCardRadius, style: .continuous)
                .strokeBorder(SdColors.border, lineWidth: 1)
        )
        .shadow(
            color: colorScheme == .dark ? .clear : Color.black.opacity(0.03),
            radius: 4,
            x: 0,
            y: 1
        )
        .onChange(of: collection.id) { _ in
            isExpanded = false
        }
    }

    private func streamOptionRow(item: FfiMediaItem, stream: FfiMediaStream) -> some View {
        let kindLabel = kindDisplayName(item.kind)
        let rowTitle = isMulti ? "\(kindLabel) #\(item.index)" : (stream.label?.isEmpty == false ? stream.label! : kindLabel)

        return Button {
            SdHaptics.light()
            coordinator.downloadItem(item, stream: stream, collection: collection)
        } label: {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(rowTitle)
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(SdColors.foreground)
                        .lineLimit(1)
                    Text(SdFormatters.streamSummary(stream))
                        .font(.caption2)
                        .foregroundStyle(SdColors.mutedForeground)
                        .lineLimit(1)
                }
                .frame(maxWidth: .infinity, alignment: .leading)

                StatusPill(text: "下载", bg: SdColors.primarySoft, fg: SdColors.primary)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .background(
                SdColors.muted,
                in: RoundedRectangle(cornerRadius: SdMetrics.insetRadius, style: .continuous)
            )
            .overlay(
                RoundedRectangle(cornerRadius: SdMetrics.insetRadius, style: .continuous)
                    .strokeBorder(SdColors.border, lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
    }

    private func kindDisplayName(_ kind: FfiMediaKind) -> String {
        switch kind {
        case .video: return "视频"
        case .image: return "图片"
        case .livePhoto: return "实况图"
        }
    }
}

// MARK: - Task Row Card

struct TaskRowCard: View {
    let task: MobileDownloadTask
    let onCancel: () -> Void

    private var detailText: String {
        var parts: [String] = [
            PlatformMeta.detect(from: task.platform)?.label ?? task.platform.uppercased()
        ]
        if task.downloadedBytes > 0 {
            if task.totalBytes > 0 {
                parts.append("\(SdFormatters.fileSize(task.downloadedBytes)) / \(SdFormatters.fileSize(task.totalBytes))")
            } else {
                parts.append(SdFormatters.fileSize(task.downloadedBytes))
            }
        }
        if case .downloading = task.state, task.speedBps > 0 {
            parts.append("\(SdFormatters.fileSize(UInt64(task.speedBps)))/s")
        }
        return parts.joined(separator: " · ")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 10) {
                leadingIndicator

                VStack(alignment: .leading, spacing: 2) {
                    Text(task.title)
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(SdColors.foreground)
                        .lineLimit(1)
                    Text(detailText)
                        .font(.caption)
                        .monospacedDigit()
                        .foregroundStyle(SdColors.mutedForeground)
                        .lineLimit(1)
                }
                .frame(maxWidth: .infinity, alignment: .leading)

                trailingBadge
            }

            if case .downloading = task.state {
                EditorialProgressBar(progress: task.totalBytes > 0 ? task.progressFraction : nil)
            } else if case .failed(let reason) = task.state {
                Text(reason)
                    .font(.caption)
                    .foregroundStyle(SdColors.destructive)
                    .lineLimit(2)
            }
        }
        .padding(14)
        .background(
            SdColors.card,
            in: RoundedRectangle(cornerRadius: SdMetrics.taskCardRadius, style: .continuous)
        )
        .overlay(
            RoundedRectangle(cornerRadius: SdMetrics.taskCardRadius, style: .continuous)
                .strokeBorder(SdColors.border, lineWidth: 1)
        )
    }

    @ViewBuilder
    private var leadingIndicator: some View {
        switch task.state {
        case .completed:
            Image(systemName: "checkmark.circle.fill")
                .font(.body)
                .foregroundStyle(SdColors.success)
                .frame(width: 20, height: 20)
        case .downloading, .savingToPhotos:
            ProgressView()
                .tint(SdColors.primary)
                .scaleEffect(0.8)
                .frame(width: 20, height: 20)
        case .failed:
            Circle()
                .fill(SdColors.destructive)
                .frame(width: 10, height: 10)
                .frame(width: 20, height: 20)
        case .cancelled:
            Circle()
                .fill(SdColors.mutedForeground)
                .frame(width: 10, height: 10)
                .frame(width: 20, height: 20)
        }
    }

    @ViewBuilder
    private var trailingBadge: some View {
        switch task.state {
        case .downloading:
            HStack(spacing: 4) {
                StatusPill(
                    text: task.totalBytes > 0 ? "\(Int(task.progressFraction * 100))%" : "下载中",
                    bg: SdColors.primarySoft,
                    fg: SdColors.primary
                )
                Button(action: onCancel) {
                    Image(systemName: "xmark")
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(SdColors.mutedForeground)
                        .frame(width: 30, height: 30)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("取消下载")
            }
        case .savingToPhotos:
            StatusPill(text: "入相册…", bg: SdColors.warningSoft, fg: SdColors.warning)
        case .completed:
            StatusPill(text: "已入相册", bg: SdColors.successSoft, fg: SdColors.success)
        case .cancelled:
            StatusPill(text: "已取消", bg: SdColors.muted, fg: SdColors.mutedForeground)
        case .failed:
            StatusPill(text: "失败", bg: SdColors.destructiveSoft, fg: SdColors.destructive)
        }
    }
}

struct EditorialProgressBar: View {
    let progress: Double?
    @State private var indeterminateOffset: CGFloat = -0.35

    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .leading) {
                Capsule()
                    .fill(SdColors.secondary)

                if let progress {
                    Capsule()
                        .fill(SdColors.primary)
                        .frame(width: max(0, geo.size.width * min(1, max(0, progress))))
                        .animation(.linear(duration: 0.16), value: progress)
                } else {
                    Capsule()
                        .fill(SdColors.primary)
                        .frame(width: geo.size.width * 0.35)
                        .offset(x: geo.size.width * indeterminateOffset)
                        .onAppear {
                            withAnimation(.easeInOut(duration: 1.05).repeatForever(autoreverses: false)) {
                                indeterminateOffset = 1.0
                            }
                        }
                }
            }
            .clipShape(Capsule())
        }
        .frame(height: 5)
    }
}

// MARK: - Button Style & Formatters

struct SdPressScaleButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.985 : 1.0)
            .opacity(configuration.isPressed ? 0.92 : 1.0)
            .animation(.easeOut(duration: 0.14), value: configuration.isPressed)
    }
}

enum SdFormatters {
    static func streamSummary(_ stream: FfiMediaStream) -> String {
        var parts: [String] = []
        if let label = stream.label, !label.isEmpty {
            parts.append(label)
        }
        if let w = stream.width, let h = stream.height {
            parts.append("\(w)×\(h)")
        }
        parts.append(stream.ext.uppercased())
        if stream.isHls {
            parts.append("HLS")
        }
        if let size = stream.filesize, size > 0 {
            parts.append(fileSize(size))
        }
        return parts.joined(separator: " · ")
    }

    static func fileSize(_ bytes: UInt64) -> String {
        if bytes >= 1024 * 1024 {
            return String(format: "%.1f MB", Double(bytes) / (1024.0 * 1024.0))
        }
        if bytes >= 1024 {
            return String(format: "%.0f KB", Double(bytes) / 1024.0)
        }
        return "\(bytes) B"
    }
}
