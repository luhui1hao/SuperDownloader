import SwiftUI
import UIKit

// MARK: - Platform Metadata

struct PlatformMeta: Equatable {
    let label: String
    let accent: Color

    static func detect(from platformOrUrl: String) -> PlatformMeta? {
        let lower = platformOrUrl.lowercased()
        if lower.contains("bilibili") || lower.contains("b23.tv") {
            return PlatformMeta(label: "B站", accent: SdColors.hex(0x00A1D6))
        }
        if lower.contains("youtube") || lower.contains("youtu.be") {
            return PlatformMeta(label: "YouTube", accent: SdColors.hex(0xE03131))
        }
        if lower.contains("douyin") {
            return PlatformMeta(label: "抖音", accent: SdColors.foreground)
        }
        if lower.contains("xiaohongshu") || lower.contains("xhslink") {
            return PlatformMeta(label: "小红书", accent: SdColors.hex(0xE8344E))
        }
        if lower.contains("twitter") || lower.contains("x.com") || lower == "x" {
            return PlatformMeta(label: "X", accent: SdColors.foreground)
        }
        if lower.contains("instagram") || lower.contains("instagr.am") {
            return PlatformMeta(label: "Instagram", accent: SdColors.hex(0xD6336C))
        }
        if lower.contains("threads.net") || lower.contains("threads.com") || lower == "threads" {
            return PlatformMeta(label: "Threads", accent: SdColors.foreground)
        }
        if lower.contains("weibo") {
            return PlatformMeta(label: "微博", accent: SdColors.hex(0xD93829))
        }
        if lower.contains("tiktok") {
            return PlatformMeta(label: "TikTok", accent: SdColors.foreground)
        }
        if lower.contains("kuaishou") || lower.contains("gifshow") || lower.contains("chenzhongtech") {
            return PlatformMeta(label: "快手", accent: SdColors.hex(0xEA580C))
        }
        if lower.contains("pinterest") || lower.contains("pin.it") {
            return PlatformMeta(label: "Pinterest", accent: SdColors.hex(0xC92A2A))
        }
        if lower.contains("reddit") || lower.contains("redd.it") {
            return PlatformMeta(label: "Reddit", accent: SdColors.hex(0xE8590C))
        }
        if lower.contains("zhihu") {
            return PlatformMeta(label: "知乎", accent: SdColors.hex(0x1971C2))
        }
        if lower == "direct" {
            return PlatformMeta(label: "直链媒体", accent: SdColors.success)
        }
        return nil
    }
}

struct FlowLayout: Layout {
    var spacing: CGFloat = 7
    var lineSpacing: CGFloat = 7

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let maxWidth = proposal.width ?? .infinity
        var currentX: CGFloat = 0
        var currentY: CGFloat = 0
        var lineHeight: CGFloat = 0
        var totalWidth: CGFloat = 0

        for subview in subviews {
            let size = subview.sizeThatFits(.unspecified)
            if currentX > 0 && currentX + size.width > maxWidth {
                currentX = 0
                currentY += lineHeight + lineSpacing
                lineHeight = 0
            }
            lineHeight = max(lineHeight, size.height)
            currentX += size.width + spacing
            totalWidth = max(totalWidth, min(maxWidth, currentX - spacing))
        }
        return CGSize(width: proposal.width ?? totalWidth, height: currentY + lineHeight)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var currentX = bounds.minX
        var currentY = bounds.minY
        var lineHeight: CGFloat = 0

        for subview in subviews {
            let size = subview.sizeThatFits(.unspecified)
            if currentX > bounds.minX && currentX + size.width > bounds.maxX {
                currentX = bounds.minX
                currentY += lineHeight + lineSpacing
                lineHeight = 0
            }
            subview.place(at: CGPoint(x: currentX, y: currentY), proposal: ProposedViewSize(size))
            lineHeight = max(lineHeight, size.height)
            currentX += size.width + spacing
        }
    }
}

// MARK: - Brand & Calm Tonal Badges

struct BrandLogoMark: View {
    var size: CGFloat = 28

    var body: some View {
        Image("BrandLogo")
            .resizable()
            .scaledToFill()
            .frame(width: size, height: size)
            .clipShape(RoundedRectangle(cornerRadius: size * 0.27, style: .continuous))
            .accessibilityLabel("SuperDownloader")
    }
}

struct PlatformDot: View {
    let meta: PlatformMeta
    var size: CGFloat = 8

    var body: some View {
        Circle()
            .fill(meta.accent)
            .frame(width: size, height: size)
    }
}

/// Restrained warm-paper tonal badge with a single 6.5pt brand color dot — zero rainbow pill overload.
struct PlatformPill: View {
    let meta: PlatformMeta

    var body: some View {
        HStack(spacing: 5.5) {
            Circle()
                .fill(meta.accent)
                .frame(width: 6.5, height: 6.5)
            Text(meta.label)
                .font(.caption.weight(.medium))
                .foregroundStyle(SdColors.foreground)
                .lineLimit(1)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 5)
        .background(SdColors.muted, in: Capsule())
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
            .padding(.horizontal, 8.5)
            .padding(.vertical, 3.5)
            .background(bg, in: Capsule())
    }
}

struct SdKeyboardDoneBar: View {
    let onDone: () -> Void

    var body: some View {
        HStack {
            Spacer()
            Button {
                SdHaptics.light()
                onDone()
            } label: {
                Text("完成")
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(SdColors.primary)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 9)
                    .background(SdColors.card, in: Capsule())
                    .overlay(
                        Capsule()
                            .strokeBorder(SdColors.hairline, lineWidth: 0.6)
                    )
                    .shadow(
                        color: Color(red: 0.12, green: 0.11, blue: 0.09).opacity(0.08),
                        radius: 10,
                        x: 0,
                        y: 3
                    )
            }
            .buttonStyle(SdPressScaleButtonStyle())
        }
        .padding(.horizontal, SdMetrics.screenPadding)
        .padding(.top, 8)
        .padding(.bottom, 12)
    }
}

// MARK: - Editorial URL Input Bar

struct UrlPillInputBar: View {
    @Binding var text: String
    var isFocused: FocusState<Bool>.Binding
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
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .center, spacing: 10) {
                TextField(
                    "",
                    text: $text,
                    prompt: Text("粘贴链接或分享口令…")
                        .foregroundColor(SdColors.mutedForeground.opacity(0.75))
                )
                .font(.body)
                .foregroundStyle(SdColors.foreground)
                .tint(SdColors.primary)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .keyboardType(.URL)
                .submitLabel(.go)
                .focused(isFocused)
                .onSubmit {
                    SdKeyboard.dismiss()
                    if !trimmedIsEmpty && !isParsing {
                        onSubmit()
                    }
                }
                .frame(minHeight: 40, alignment: .center)

                if !text.isEmpty && !isParsing {
                    Button {
                        text = ""
                    } label: {
                        Image(systemName: "xmark.circle.fill")
                            .font(.body)
                            .foregroundStyle(SdColors.mutedForeground.opacity(0.65))
                            .frame(width: 34, height: 34)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("清空")
                }

                Button {
                    SdHaptics.light()
                    SdKeyboard.dismiss()
                    onSubmit()
                } label: {
                    ZStack {
                        if isParsing {
                            ProgressView()
                                .tint(SdColors.primary)
                                .scaleEffect(0.85)
                        } else {
                            Image(systemName: "arrow.up")
                                .font(.subheadline.weight(.bold))
                                .foregroundStyle(trimmedIsEmpty ? SdColors.mutedForeground : SdColors.primaryForeground)
                        }
                    }
                    .frame(width: 38, height: 38)
                    .background(
                        (!trimmedIsEmpty && !isParsing) ? SdColors.primary : SdColors.muted,
                        in: Circle()
                    )
                }
                .buttonStyle(SdPressScaleButtonStyle())
                .disabled(trimmedIsEmpty || isParsing)
                .accessibilityLabel("解析链接")
            }
            .padding(.leading, 16)
            .padding(.trailing, 12)
            .padding(.top, 12)
            .padding(.bottom, 10)

            Rectangle()
                .fill(SdColors.hairline)
                .frame(height: 0.5)
                .padding(.horizontal, 14)

            HStack(alignment: .center, spacing: 8) {
                if let detected = detectedPlatform {
                    PlatformPill(meta: detected)
                        .transition(.opacity.combined(with: .scale(scale: 0.95)))
                } else {
                    Text("自动识别 13+ 平台与媒体直链")
                        .font(.caption)
                        .foregroundStyle(SdColors.mutedForeground)
                        .lineLimit(1)
                }

                Spacer(minLength: 8)

                Button {
                    SdHaptics.light()
                    SdKeyboard.dismiss()
                    onPasteAndParse()
                } label: {
                    HStack(spacing: 5) {
                        Image(systemName: "doc.on.clipboard")
                            .font(.caption2.weight(.semibold))
                        Text("粘贴并解析")
                            .font(.caption.weight(.medium))
                    }
                    .foregroundStyle(SdColors.primary)
                    .padding(.horizontal, 11)
                    .padding(.vertical, 6)
                    .background(SdColors.primarySoft, in: Capsule())
                    .contentShape(Capsule())
                }
                .buttonStyle(SdPressScaleButtonStyle())
                .disabled(isParsing)
                .opacity(isParsing ? 0.55 : 1)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 9)
            .animation(.easeOut(duration: 0.18), value: detectedPlatform)
        }
        .sdSurface(radius: SdMetrics.heroCardRadius, elevated: true)
    }
}

// MARK: - Remote Thumbnail (with Referer support)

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
                    Image(systemName: isVideo ? "play.fill" : "photo")
                        .font(.title3.weight(.medium))
                        .foregroundStyle(SdColors.mutedForeground.opacity(0.6))
                }
            }
            .clipped()
            .overlay {
                if isVideo && loadedImage != nil {
                    Circle()
                        .fill(Color.black.opacity(0.48))
                        .frame(width: 28, height: 28)
                        .overlay {
                            Image(systemName: "play.fill")
                                .font(.caption2.weight(.bold))
                                .foregroundStyle(.white)
                                .offset(x: 1)
                        }
                }
            }
            .overlay(alignment: .bottomTrailing) {
                if itemCount > 1 {
                    Text("\(itemCount) 项")
                        .font(.system(size: 10, weight: .semibold))
                        .monospacedDigit()
                        .foregroundStyle(.white)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2.5)
                        .background(
                            Color.black.opacity(0.62),
                            in: RoundedRectangle(cornerRadius: 6, style: .continuous)
                        )
                        .padding(5)
                }
            }
            .clipShape(RoundedRectangle(cornerRadius: SdMetrics.controlRadius, style: .continuous))
            .task(id: urlString) {
                loadedImage = nil
                guard let raw = urlString, !raw.isEmpty, let url = URL(string: raw) else { return }
                var request = URLRequest(url: url, timeoutInterval: 8)
                request.setValue(
                    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
                    forHTTPHeaderField: "User-Agent"
                )
                let lowerRaw = raw.lowercased()
                if lowerRaw.contains("xhscdn") {
                    request.setValue("https://www.xiaohongshu.com/", forHTTPHeaderField: "Referer")
                } else if lowerRaw.contains("hdslb.com") || lowerRaw.contains("bilivideo") {
                    request.setValue("https://www.bilibili.com/", forHTTPHeaderField: "Referer")
                } else if lowerRaw.contains("douyinpic") || lowerRaw.contains("byteimg") {
                    request.setValue("https://www.douyin.com/", forHTTPHeaderField: "Referer")
                } else if lowerRaw.contains("cdninstagram") || lowerRaw.contains("fbcdn") {
                    request.setValue("https://www.instagram.com/", forHTTPHeaderField: "Referer")
                } else if lowerRaw.contains("sinaimg") || lowerRaw.contains("weibocdn") {
                    request.setValue("https://m.weibo.cn/", forHTTPHeaderField: "Referer")
                } else if lowerRaw.contains("kwimgs") {
                    request.setValue("https://www.kuaishou.com/", forHTTPHeaderField: "Referer")
                } else if lowerRaw.contains("tiktokcdn") {
                    request.setValue("https://www.tiktok.com/", forHTTPHeaderField: "Referer")
                } else if lowerRaw.contains("zhimg") {
                    request.setValue("https://www.zhihu.com/", forHTTPHeaderField: "Referer")
                }
                if let (data, _) = try? await URLSession.shared.data(for: request),
                   let image = UIImage(data: data) {
                    loadedImage = image
                }
            }
    }
}

// MARK: - Media Preview Card

struct MediaCollectionCard: View {
    @EnvironmentObject private var coordinator: DownloadCoordinator
    let collection: FfiMediaCollection

    @State private var isExpanded = false

    private var firstItem: FfiMediaItem? { collection.items.first }
    private var firstStream: FfiMediaStream? { firstItem?.streams.first }
    private var isMulti: Bool { collection.items.count > 1 }
    private var totalStreams: Int { collection.items.reduce(0) { $0 + $1.streams.count } }

    private var platformMeta: PlatformMeta {
        PlatformMeta.detect(from: collection.platform)
            ?? PlatformMeta(label: collection.platform.uppercased(), accent: SdColors.mutedForeground)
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
            return "下载全部 (\(collection.items.count) 项)"
        }
        if firstItem?.kind == .video {
            return "下载最高画质"
        }
        if firstItem?.kind == .audio {
            return "保存音频"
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
                .frame(width: 104, height: 78)

                VStack(alignment: .leading, spacing: 6) {
                    HStack(spacing: 6) {
                        PlatformPill(meta: platformMeta)
                        if firstItem?.kind == .livePhoto {
                            StatusPill(text: "实况图", bg: SdColors.warningSoft, fg: SdColors.warning)
                        }
                    }

                    Text(collection.title)
                        .font(.subheadline.weight(.semibold))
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
                HStack(spacing: 6) {
                    Image(systemName: "arrow.down.to.line")
                        .font(.subheadline.weight(.semibold))
                    Text(primaryCtaTitle)
                        .font(.subheadline.weight(.semibold))
                }
                .foregroundStyle(SdColors.primaryForeground)
                .frame(maxWidth: .infinity)
                .frame(minHeight: 46)
                .background(
                    SdColors.primary,
                    in: RoundedRectangle(cornerRadius: SdMetrics.controlRadius, style: .continuous)
                )
            }
            .buttonStyle(SdPressScaleButtonStyle())

            if isMulti || totalStreams > 1 {
                VStack(alignment: .leading, spacing: 0) {
                    Button {
                        withAnimation(.easeOut(duration: 0.2)) {
                            isExpanded.toggle()
                        }
                    } label: {
                        HStack(spacing: 5) {
                            Text(isMulti ? "选择单项媒体 (\(collection.items.count))" : "更多画质选项 (\(totalStreams))")
                                .font(.caption.weight(.medium))
                                .foregroundStyle(SdColors.mutedForeground)
                            Spacer()
                            Image(systemName: isExpanded ? "chevron.up" : "chevron.down")
                                .font(.caption2.weight(.semibold))
                                .foregroundStyle(SdColors.mutedForeground)
                        }
                        .padding(.vertical, 6)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)

                    if isExpanded {
                        VStack(spacing: 0) {
                            let pairs = flattenedStreamPairs
                            ForEach(Array(pairs.enumerated()), id: \.offset) { idx, pair in
                                Rectangle()
                                    .fill(SdColors.hairline)
                                    .frame(height: 0.5)
                                streamOptionRow(item: pair.0, stream: pair.1)
                                    .id("\(pair.0.index)-\(pair.1.id)-\(idx)")
                            }
                        }
                        .padding(.top, 2)
                        .transition(.opacity)
                    }
                }
            }
        }
        .padding(16)
        .sdSurface(radius: SdMetrics.cardRadius, elevated: true)
        .onChange(of: collection.id) { _ in
            isExpanded = false
        }
    }

    private var flattenedStreamPairs: [(FfiMediaItem, FfiMediaStream)] {
        collection.items.flatMap { item in
            item.streams.map { (item, $0) }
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
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(SdColors.foreground)
                        .lineLimit(1)
                    Text(SdFormatters.streamSummary(stream))
                        .font(.caption)
                        .monospacedDigit()
                        .foregroundStyle(SdColors.mutedForeground)
                        .lineLimit(1)
                }
                .frame(maxWidth: .infinity, alignment: .leading)

                Image(systemName: "arrow.down.circle")
                    .font(.body)
                    .foregroundStyle(SdColors.primary)
            }
            .padding(.vertical, 11)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    private func kindDisplayName(_ kind: FfiMediaKind) -> String {
        switch kind {
        case .video: return "视频"
        case .image: return "图片"
        case .livePhoto: return "实况图"
        case .audio: return "音频"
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
            HStack(spacing: 12) {
                leadingIndicator

                VStack(alignment: .leading, spacing: 3) {
                    Text(task.title)
                        .font(.subheadline.weight(.medium))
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
        .padding(.horizontal, 15)
        .padding(.vertical, 13)
        .sdSurface(radius: SdMetrics.taskCardRadius, elevated: false)
    }

    @ViewBuilder
    private var leadingIndicator: some View {
        switch task.state {
        case .completed:
            Image(systemName: "checkmark.circle.fill")
                .font(.body)
                .foregroundStyle(SdColors.success)
                .frame(width: 22, height: 22)
        case .downloading, .savingToPhotos:
            ProgressView()
                .tint(SdColors.primary)
                .scaleEffect(0.82)
                .frame(width: 22, height: 22)
        case .failed:
            Image(systemName: "exclamationmark.circle.fill")
                .font(.body)
                .foregroundStyle(SdColors.destructive)
                .frame(width: 22, height: 22)
        case .cancelled:
            Image(systemName: "minus.circle")
                .font(.body)
                .foregroundStyle(SdColors.mutedForeground)
                .frame(width: 22, height: 22)
        }
    }

    @ViewBuilder
    private var trailingBadge: some View {
        switch task.state {
        case .downloading:
            HStack(spacing: 4) {
                Text(task.totalBytes > 0 ? "\(Int(task.progressFraction * 100))%" : "下载中")
                    .font(.caption.weight(.semibold))
                    .monospacedDigit()
                    .foregroundStyle(SdColors.primary)
                Button(action: onCancel) {
                    Image(systemName: "xmark")
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(SdColors.mutedForeground)
                        .frame(width: 34, height: 34)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("取消下载")
            }
        case .savingToPhotos:
            StatusPill(text: "入相册…", bg: SdColors.warningSoft, fg: SdColors.warning)
        case .completed:
            Text("已保存")
                .font(.caption.weight(.medium))
                .foregroundStyle(SdColors.success)
        case .cancelled:
            Text("已取消")
                .font(.caption)
                .foregroundStyle(SdColors.mutedForeground)
        case .failed:
            Text("失败")
                .font(.caption.weight(.medium))
                .foregroundStyle(SdColors.destructive)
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
        .frame(height: 3.5)
    }
}

// MARK: - Button Style & Formatters

struct SdPressScaleButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.985 : 1.0)
            .opacity(configuration.isPressed ? 0.9 : 1.0)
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
