import SwiftUI
import UIKit

private enum WorkspaceTab: String, CaseIterable {
    case downloads = "下载"
    case settings = "设置"
}

struct ContentView: View {
    @EnvironmentObject private var coordinator: DownloadCoordinator
    @Namespace private var tabNamespace

    @State private var selectedTab: WorkspaceTab = .downloads
    @State private var loginTarget: LoginSite?
    @State private var pendingRetryUrl: String?
    @State private var sessionRefreshTick = 0

    private var activeDownloadCount: Int {
        coordinator.tasks.filter {
            if case .downloading = $0.state { return true }
            if case .savingToPhotos = $0.state { return true }
            return false
        }.count
    }

    var body: some View {
        VStack(spacing: 0) {
            editorialHeader

            Rectangle()
                .fill(SdColors.border)
                .frame(height: 1)

            Group {
                switch selectedTab {
                case .downloads:
                    DownloadsWorkspaceView(
                        onOpenVerify: { site, retryUrl in
                            pendingRetryUrl = retryUrl
                            loginTarget = site
                        }
                    )
                case .settings:
                    SettingsWorkspaceView(
                        refreshTick: sessionRefreshTick,
                        onSessionsMutated: {
                            sessionRefreshTick += 1
                        },
                        onOpenLogin: { site in
                            pendingRetryUrl = nil
                            loginTarget = site
                        }
                    )
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .background(SdColors.background.ignoresSafeArea())
        .onChange(of: coordinator.pendingCookieSyncUri) { uri in
            if let uri, !uri.isEmpty {
                loginTarget = nil
                selectedTab = .settings
            }
        }
        .sheet(item: $loginTarget, onDismiss: {
            Task {
                await IosPlatformBridge.syncCookiesToAppGroupAsync()
                sessionRefreshTick += 1
            }
        }) { site in
            WebLoginSheet(site: site) {
                sessionRefreshTick += 1
                if let retryUrl = pendingRetryUrl {
                    pendingRetryUrl = nil
                    Task {
                        await coordinator.parse(url: retryUrl)
                    }
                }
            }
        }
    }

    private var editorialHeader: some View {
        HStack(spacing: 12) {
            HStack(spacing: 10) {
                BrandLogoMark(size: 30)
                Text("SuperDownloader")
                    .font(.title3.weight(.semibold))
                    .tracking(-0.3)
                    .foregroundStyle(SdColors.foreground)
                    .lineLimit(1)
                    .minimumScaleFactor(0.85)
            }

            Spacer(minLength: 8)

            headerSegmentSwitcher
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 12)
        .background(SdColors.background)
    }

    private var headerSegmentSwitcher: some View {
        HStack(spacing: 2) {
            ForEach(WorkspaceTab.allCases, id: \.self) { tab in
                let isSelected = selectedTab == tab
                Button {
                    guard selectedTab != tab else { return }
                    SdHaptics.selection()
                    withAnimation(.spring(response: 0.26, dampingFraction: 0.84)) {
                        selectedTab = tab
                    }
                } label: {
                    HStack(spacing: 5) {
                        Text(tab.rawValue)
                            .font(.caption.weight(isSelected ? .semibold : .medium))
                            .foregroundStyle(isSelected ? SdColors.foreground : SdColors.mutedForeground)

                        if tab == .downloads && activeDownloadCount > 0 {
                            Circle()
                                .fill(SdColors.primary)
                                .frame(width: 6, height: 6)
                        }
                    }
                    .padding(.horizontal, 14)
                    .padding(.vertical, 7)
                    .background {
                        if isSelected {
                            RoundedRectangle(cornerRadius: 10, style: .continuous)
                                .fill(SdColors.card)
                                .shadow(color: Color.black.opacity(0.06), radius: 2, x: 0, y: 1)
                                .matchedGeometryEffect(id: "ActiveSegment", in: tabNamespace)
                        }
                    }
                    .contentShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                }
                .buttonStyle(.plain)
            }
        }
        .padding(3)
        .background(
            SdColors.secondary,
            in: RoundedRectangle(cornerRadius: SdMetrics.controlRadius, style: .continuous)
        )
        .overlay(
            RoundedRectangle(cornerRadius: SdMetrics.controlRadius, style: .continuous)
                .strokeBorder(SdColors.border, lineWidth: 1)
        )
    }
}

// MARK: - Downloads Workspace

private struct DownloadsWorkspaceView: View {
    @EnvironmentObject private var coordinator: DownloadCoordinator
    let onOpenVerify: (LoginSite, String) -> Void

    private var activeCount: Int {
        coordinator.tasks.filter {
            if case .downloading = $0.state { return true }
            if case .savingToPhotos = $0.state { return true }
            return false
        }.count
    }

    var body: some View {
        ScrollView {
            LazyVStack(spacing: 16) {
                UrlPillInputBar(
                    text: $coordinator.inputUrl,
                    isParsing: coordinator.isParsing,
                    onPasteAndParse: {
                        if let raw = UIPasteboard.general.string?.trimmingCharacters(in: .whitespacesAndNewlines),
                           !raw.isEmpty {
                            coordinator.inputUrl = raw
                            Task { await coordinator.parse(url: raw) }
                        }
                    },
                    onSubmit: {
                        let current = coordinator.inputUrl
                        Task { await coordinator.parse(url: current) }
                    }
                )

                if let error = coordinator.parseError {
                    parseErrorCard(error: error)
                }

                if let collection = coordinator.parsedCollection {
                    MediaCollectionCard(collection: collection)
                }

                if !coordinator.tasks.isEmpty {
                    HStack {
                        Text("下载任务 (\(coordinator.tasks.count))")
                            .font(.callout.weight(.semibold))
                            .foregroundStyle(SdColors.foreground)
                        Spacer()
                        if activeCount > 0 {
                            StatusPill(
                                text: "\(activeCount) 个进行中",
                                bg: SdColors.primarySoft,
                                fg: SdColors.primary
                            )
                        }
                    }
                    .padding(.top, 4)

                    ForEach(coordinator.tasks) { task in
                        TaskRowCard(task: task) {
                            coordinator.cancel(taskId: task.id)
                        }
                    }
                } else if coordinator.parsedCollection == nil && coordinator.parseError == nil {
                    EmptyGuideCard()
                }
            }
            .padding(.horizontal, SdMetrics.screenPadding)
            .padding(.vertical, 16)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(SdColors.background)
    }

    private func parseErrorCard(error: String) -> some View {
        let verifySite = LoginSite.detect(input: coordinator.inputUrl, error: error)

        return VStack(alignment: .leading, spacing: 10) {
            Text(error)
                .font(.subheadline)
                .foregroundStyle(SdColors.destructive)
                .fixedSize(horizontal: false, vertical: true)

            if let site = verifySite {
                Button {
                    SdHaptics.light()
                    onOpenVerify(site, coordinator.inputUrl)
                } label: {
                    Text("打开内置浏览器完成 \(site.shortName) 验证并重试")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(SdColors.primaryForeground)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 11)
                        .padding(.horizontal, 14)
                        .background(
                            SdColors.primary,
                            in: RoundedRectangle(cornerRadius: SdMetrics.insetRadius, style: .continuous)
                        )
                }
                .buttonStyle(SdPressScaleButtonStyle())
            }
        }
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
    }
}

private struct EmptyGuideCard: View {
    private let supportedKeys = ["douyin", "xiaohongshu", "twitter", "instagram", "reddit", "zhihu"]

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("两种极速下载方式")
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(SdColors.foreground)

            Text("1. 在抖音、小红书、X 或浏览器中点「分享 → SuperDownloader」，不离开当前 App 即可半屏直下。\n2. 直接复制整段分享口令，点击上方「粘贴并解析」，自动提取链接并保存到系统相册。")
                .font(.caption)
                .foregroundStyle(SdColors.mutedForeground)
                .lineSpacing(4)
                .fixedSize(horizontal: false, vertical: true)

            Rectangle()
                .fill(SdColors.border)
                .frame(height: 1)

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    ForEach(supportedKeys, id: \.self) { key in
                        if let meta = PlatformMeta.detect(from: key) {
                            PlatformPill(meta: meta)
                        }
                    }
                }
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(
            SdColors.card,
            in: RoundedRectangle(cornerRadius: SdMetrics.cardRadius, style: .continuous)
        )
        .overlay(
            RoundedRectangle(cornerRadius: SdMetrics.cardRadius, style: .continuous)
                .strokeBorder(SdColors.border, lineWidth: 1)
        )
    }
}

// MARK: - Settings Workspace

private struct SettingsWorkspaceView: View {
    @EnvironmentObject private var coordinator: DownloadCoordinator
    let refreshTick: Int
    let onSessionsMutated: () -> Void
    let onOpenLogin: (LoginSite) -> Void

    @State private var sessionStates: [LoginSite: Bool] = [:]
    @State private var sitePendingClear: LoginSite?
    @State private var showClearAllConfirm = false
    @State private var showQrScanner = false
    @State private var showPasteSyncAlert = false
    @State private var manualSyncUri = ""
    @State private var isSyncingDesktop = false
    @State private var syncNotice: (isSuccess: Bool, message: String)?

    private var hasAnySession: Bool {
        sessionStates.values.contains(true)
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                desktopSyncSection

                VStack(alignment: .leading, spacing: 8) {
                    HStack {
                        Text("平台会话与登录")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(SdColors.mutedForeground)

                        Spacer()

                        if hasAnySession {
                            Button {
                                SdHaptics.light()
                                showClearAllConfirm = true
                            } label: {
                                Text("清除全部")
                                    .font(.caption.weight(.medium))
                                    .foregroundStyle(SdColors.destructive)
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(.horizontal, 4)

                    VStack(spacing: 0) {
                        ForEach(Array(LoginSite.allCases.enumerated()), id: \.element.id) { index, site in
                            let hasSession = sessionStates[site] ?? false
                            HStack(spacing: 8) {
                                Button {
                                    SdHaptics.selection()
                                    onOpenLogin(site)
                                } label: {
                                    HStack(spacing: 10) {
                                        if let meta = PlatformMeta.detect(from: site.platformKey) {
                                            PlatformPill(meta: meta)
                                        }

                                        Text(site.displayName)
                                            .font(.subheadline.weight(.semibold))
                                            .foregroundStyle(SdColors.foreground)
                                            .lineLimit(1)
                                            .minimumScaleFactor(0.85)

                                        Spacer(minLength: 4)

                                        if hasSession {
                                            StatusPill(text: "已有会话", bg: SdColors.successSoft, fg: SdColors.success)
                                        } else {
                                            StatusPill(text: "登录 / 验证", bg: SdColors.muted, fg: SdColors.mutedForeground)
                                        }
                                    }
                                    .frame(minHeight: 52)
                                    .contentShape(Rectangle())
                                }
                                .buttonStyle(.plain)

                                if hasSession {
                                    Button {
                                        SdHaptics.light()
                                        sitePendingClear = site
                                    } label: {
                                        Text("清除")
                                            .font(.caption2.weight(.medium))
                                            .foregroundStyle(SdColors.destructive)
                                            .padding(.horizontal, 9)
                                            .padding(.vertical, 5)
                                            .background(SdColors.destructiveSoft, in: Capsule())
                                            .contentShape(Rectangle())
                                    }
                                    .buttonStyle(.plain)
                                    .accessibilityLabel("清除\(site.displayName)登录态")
                                } else {
                                    Image(systemName: "chevron.right")
                                        .font(.caption.weight(.semibold))
                                        .foregroundStyle(SdColors.mutedForeground)
                                }
                            }
                            .padding(.horizontal, 16)

                            if index < LoginSite.allCases.count - 1 {
                                Rectangle()
                                    .fill(SdColors.border)
                                    .frame(height: 1)
                                    .padding(.horizontal, 16)
                            }
                        }
                    }
                    .background(
                        SdColors.card,
                        in: RoundedRectangle(cornerRadius: SdMetrics.cardRadius, style: .continuous)
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: SdMetrics.cardRadius, style: .continuous)
                            .strokeBorder(SdColors.border, lineWidth: 1)
                    )
                }

                VStack(alignment: .leading, spacing: 8) {
                    Text("网络代理")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(SdColors.mutedForeground)
                        .padding(.horizontal, 4)

                    VStack(alignment: .leading, spacing: 10) {
                        HStack(spacing: 8) {
                            Image(systemName: "gearshape.fill")
                                .font(.subheadline)
                                .foregroundStyle(SdColors.primary)
                            Text("HTTP / SOCKS5 代理地址")
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(SdColors.foreground)
                        }

                        TextField(
                            "",
                            text: $coordinator.proxy,
                            prompt: Text("留空则直连，例如 http://127.0.0.1:7890")
                                .foregroundColor(SdColors.mutedForeground.opacity(0.8))
                        )
                        .font(.subheadline)
                        .foregroundStyle(SdColors.foreground)
                        .tint(SdColors.primary)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .keyboardType(.URL)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 12)
                        .background(
                            SdColors.muted,
                            in: RoundedRectangle(cornerRadius: SdMetrics.insetRadius, style: .continuous)
                        )
                        .overlay(
                            RoundedRectangle(cornerRadius: SdMetrics.insetRadius, style: .continuous)
                                .strokeBorder(SdColors.border, lineWidth: 1)
                        )

                        Text("核心引擎由 Rust sd-core 驱动 · 100% 本地解析 · 零外部依赖")
                            .font(.caption2)
                            .foregroundStyle(SdColors.mutedForeground)
                    }
                    .padding(16)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(
                        SdColors.card,
                        in: RoundedRectangle(cornerRadius: SdMetrics.cardRadius, style: .continuous)
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: SdMetrics.cardRadius, style: .continuous)
                            .strokeBorder(SdColors.border, lineWidth: 1)
                    )
                }
            }
            .padding(.horizontal, SdMetrics.screenPadding)
            .padding(.vertical, 16)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(SdColors.background)
        .task(id: refreshTick) {
            await refreshSessions()
        }
        .task(id: coordinator.pendingCookieSyncUri) {
            if let uri = coordinator.pendingCookieSyncUri, !uri.isEmpty {
                coordinator.pendingCookieSyncUri = nil
                await runDesktopSync(rawUri: uri)
            }
        }
        .sheet(isPresented: $showQrScanner) {
            QrScannerSheet { scanned in
                Task {
                    await runDesktopSync(rawUri: scanned)
                }
            }
        }
        .alert("粘贴桌面端同步链接", isPresented: $showPasteSyncAlert) {
            TextField("superdownloader://cookie-sync?...", text: $manualSyncUri)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
            Button("立即同步") {
                let raw = manualSyncUri.trimmingCharacters(in: .whitespacesAndNewlines)
                if !raw.isEmpty {
                    Task { await runDesktopSync(rawUri: raw) }
                }
            }
            Button("取消", role: .cancel) {}
        } message: {
            Text("请粘贴从桌面端复制的 superdownloader://cookie-sync?... 链接")
        }
        .confirmationDialog(
            "清除 \(sitePendingClear?.displayName ?? "") 的登录态？",
            isPresented: Binding(
                get: { sitePendingClear != nil },
                set: { if !$0 { sitePendingClear = nil } }
            ),
            titleVisibility: .visible
        ) {
            Button("清除登录态", role: .destructive) {
                guard let site = sitePendingClear else { return }
                sitePendingClear = nil
                Task {
                    await IosPlatformBridge.clearSession(forDomains: site.cookieDomains)
                    await refreshSessions()
                }
            }
            Button("取消", role: .cancel) {
                sitePendingClear = nil
            }
        } message: {
            Text("将清除该平台的 Cookie 与网页缓存，之后需要重新登录或验证。")
        }
        .confirmationDialog(
            "清除全部平台的登录态？",
            isPresented: $showClearAllConfirm,
            titleVisibility: .visible
        ) {
            Button("清除全部", role: .destructive) {
                Task {
                    await IosPlatformBridge.clearAllSessions()
                    await refreshSessions()
                }
            }
            Button("取消", role: .cancel) {}
        } message: {
            Text("将清空内置浏览器中的所有平台 Cookie 与本地存储数据。")
        }
    }

    private var desktopSyncSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("桌面端一键同步")
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(SdColors.mutedForeground)
                .padding(.horizontal, 4)

            VStack(alignment: .leading, spacing: 10) {
                Text("扫码同步桌面登录态")
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(SdColors.foreground)

                Text("在电脑端打开「设置 → 网络与登录 → 手机端同步」生成二维码，手机扫码即可通过局域网端到端加密同步全部已登录平台会话，免重复登录。")
                    .font(.caption)
                    .foregroundStyle(SdColors.mutedForeground)
                    .lineSpacing(3)
                    .fixedSize(horizontal: false, vertical: true)

                HStack(spacing: 8) {
                    Button {
                        SdHaptics.light()
                        showQrScanner = true
                    } label: {
                        HStack(spacing: 6) {
                            if isSyncingDesktop {
                                ProgressView()
                                    .tint(SdColors.primaryForeground)
                                    .scaleEffect(0.8)
                            } else {
                                Image(systemName: "qrcode.viewfinder")
                                    .font(.caption.weight(.semibold))
                                Text("扫码同步")
                                    .font(.caption.weight(.semibold))
                            }
                        }
                        .foregroundStyle(SdColors.primaryForeground)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 10)
                        .background(
                            SdColors.primary,
                            in: RoundedRectangle(cornerRadius: SdMetrics.insetRadius, style: .continuous)
                        )
                    }
                    .buttonStyle(SdPressScaleButtonStyle())
                    .disabled(isSyncingDesktop)

                    Button {
                        SdHaptics.light()
                        let clip = UIPasteboard.general.string?.trimmingCharacters(in: .whitespacesAndNewlines)
                        if let clip, CookieSyncClient.isCookieSyncUri(clip) {
                            Task { await runDesktopSync(rawUri: clip) }
                        } else {
                            manualSyncUri = clip ?? ""
                            showPasteSyncAlert = true
                        }
                    } label: {
                        Text("粘贴链接")
                            .font(.caption.weight(.medium))
                            .foregroundStyle(SdColors.foreground)
                            .padding(.horizontal, 14)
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
                    .disabled(isSyncingDesktop)
                }

                if let syncNotice {
                    Text(syncNotice.message)
                        .font(.caption)
                        .foregroundStyle(syncNotice.isSuccess ? SdColors.success : SdColors.destructive)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                        .background(
                            syncNotice.isSuccess ? SdColors.successSoft : SdColors.destructiveSoft,
                            in: RoundedRectangle(cornerRadius: 12, style: .continuous)
                        )
                }
            }
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                SdColors.card,
                in: RoundedRectangle(cornerRadius: SdMetrics.cardRadius, style: .continuous)
            )
            .overlay(
                RoundedRectangle(cornerRadius: SdMetrics.cardRadius, style: .continuous)
                    .strokeBorder(SdColors.border, lineWidth: 1)
            )
        }
    }

    private func runDesktopSync(rawUri: String) async {
        guard !isSyncingDesktop else { return }
        isSyncingDesktop = true
        syncNotice = nil
        defer { isSyncingDesktop = false }

        do {
            let result = try await CookieSyncClient.syncFromDesktop(rawUri: rawUri)
            await refreshSessions()
            onSessionsMutated()
            SdHaptics.light()
            let names = result.displayNames.joined(separator: "、")
            syncNotice = (true, "已同步 \(names)（共 \(result.cookieCount) 条 Cookie）")
        } catch {
            syncNotice = (false, error.localizedDescription)
        }
    }

    private func refreshSessions() async {
        var updated: [LoginSite: Bool] = [:]
        for site in LoginSite.allCases {
            updated[site] = await IosPlatformBridge.hasAuthenticatedSession(
                forDomains: site.authCookieDomains,
                matching: site.isAuthenticatedCookie
            )
        }
        sessionStates = updated
    }
}
