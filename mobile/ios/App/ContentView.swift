import SwiftUI
import UIKit

private enum WorkspaceTab: Hashable {
    case downloads
    case settings
}

struct ContentView: View {
    @EnvironmentObject private var coordinator: DownloadCoordinator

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
        TabView(selection: $selectedTab) {
            NavigationStack {
                DownloadsWorkspaceView(
                    onOpenVerify: { site, retryUrl in
                        pendingRetryUrl = retryUrl
                        loginTarget = site
                    }
                )
                .navigationTitle("SuperDownloader")
                .navigationBarTitleDisplayMode(.large)
            }
            .tabItem {
                Label("下载", systemImage: "arrow.down.circle")
            }
            .badge(activeDownloadCount)
            .tag(WorkspaceTab.downloads)

            NavigationStack {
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
                .navigationTitle("设置")
                .navigationBarTitleDisplayMode(.large)
            }
            .tabItem {
                Label("设置", systemImage: "gearshape")
            }
            .tag(WorkspaceTab.settings)
        }
        .tint(SdColors.primary)
        .onChange(of: selectedTab) { _ in
            SdKeyboard.dismiss()
        }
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
}

// MARK: - Downloads Workspace

private struct DownloadsWorkspaceView: View {
    @EnvironmentObject private var coordinator: DownloadCoordinator
    let onOpenVerify: (LoginSite, String) -> Void
    @FocusState private var isUrlFocused: Bool

    private var activeCount: Int {
        coordinator.tasks.filter {
            if case .downloading = $0.state { return true }
            if case .savingToPhotos = $0.state { return true }
            return false
        }.count
    }

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 20) {
                UrlPillInputBar(
                    text: $coordinator.inputUrl,
                    isFocused: $isUrlFocused,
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
                    VStack(alignment: .leading, spacing: 10) {
                        HStack(alignment: .firstTextBaseline) {
                            Text("下载任务")
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(SdColors.mutedForeground)
                            Spacer()
                            if activeCount > 0 {
                                Text("\(activeCount) 个进行中")
                                    .font(.caption.weight(.medium))
                                    .monospacedDigit()
                                    .foregroundStyle(SdColors.primary)
                            } else {
                                Text("\(coordinator.tasks.count) 项")
                                    .font(.caption)
                                    .monospacedDigit()
                                    .foregroundStyle(SdColors.mutedForeground)
                            }
                        }
                        .padding(.horizontal, 4)

                        VStack(spacing: 10) {
                            ForEach(coordinator.tasks) { task in
                                TaskRowCard(task: task) {
                                    coordinator.cancel(taskId: task.id)
                                }
                            }
                        }
                    }
                } else if coordinator.parsedCollection == nil && coordinator.parseError == nil {
                    EditorialEmptyGuide(supportedKeys: coordinator.supportedPlatforms)
                        .padding(.top, 4)
                }
            }
            .padding(.horizontal, SdMetrics.screenPadding)
            .padding(.top, 8)
            .padding(.bottom, 28)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(SdColors.background.ignoresSafeArea())
        .contentShape(Rectangle())
        .onTapGesture {
            isUrlFocused = false
            SdKeyboard.dismiss()
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if isUrlFocused {
                SdKeyboardDoneBar {
                    isUrlFocused = false
                    SdKeyboard.dismiss()
                }
                .transition(.opacity.combined(with: .move(edge: .bottom)))
            }
        }
        .animation(.easeOut(duration: 0.18), value: isUrlFocused)
    }

    private func parseErrorCard(error: String) -> some View {
        let verifySite = LoginSite.detect(input: coordinator.inputUrl, error: error)

        return VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .top, spacing: 10) {
                Image(systemName: "exclamationmark.triangle.fill")
                    .font(.subheadline)
                    .foregroundStyle(SdColors.destructive)
                    .padding(.top, 1)

                Text(error)
                    .font(.subheadline)
                    .foregroundStyle(SdColors.destructive)
                    .fixedSize(horizontal: false, vertical: true)
            }

            if let site = verifySite {
                Button {
                    SdHaptics.light()
                    onOpenVerify(site, coordinator.inputUrl)
                } label: {
                    Text("打开内置浏览器完成 \(site.shortName) 验证并重试")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(SdColors.primaryForeground)
                        .frame(maxWidth: .infinity)
                        .frame(minHeight: 42)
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
            in: RoundedRectangle(cornerRadius: SdMetrics.taskCardRadius, style: .continuous)
        )
    }
}

/// Airy, borderless-canvas editorial empty state — avoids card-in-card monotony and rainbow pills.
private struct EditorialEmptyGuide: View {
    let supportedKeys: [String]

    private var displayKeys: [String] {
        supportedKeys.isEmpty
            ? [
                "bilibili", "youtube", "douyin", "xiaohongshu", "twitter",
                "instagram", "threads", "weibo", "tiktok", "kuaishou",
                "pinterest", "reddit", "zhihu", "direct",
            ]
            : supportedKeys
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 22) {
            VStack(alignment: .leading, spacing: 14) {
                guideStepRow(
                    icon: "square.and.arrow.up",
                    title: "系统分享菜单直下",
                    detail: "在其他 App 中点「分享 → SuperDownloader」，半屏解析保存"
                )
                guideStepRow(
                    icon: "doc.on.clipboard",
                    title: "分享口令一键识别",
                    detail: "复制整段口令或链接，点上方「粘贴并解析」自动提取"
                )
            }
            .padding(.horizontal, 4)

            Rectangle()
                .fill(SdColors.hairline)
                .frame(height: 0.5)

            VStack(alignment: .leading, spacing: 10) {
                Text("支持平台 (\(displayKeys.count))")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(SdColors.mutedForeground)
                    .padding(.horizontal, 4)

                FlowLayout(spacing: 7, lineSpacing: 7) {
                    ForEach(displayKeys, id: \.self) { key in
                        if let meta = PlatformMeta.detect(from: key) {
                            PlatformPill(meta: meta)
                        }
                    }
                }
            }
        }
    }

    private func guideStepRow(icon: String, title: String, detail: String) -> some View {
        HStack(alignment: .top, spacing: 12) {
            Image(systemName: icon)
                .font(.subheadline.weight(.medium))
                .foregroundStyle(SdColors.primary)
                .frame(width: 34, height: 34)
                .background(SdColors.primarySoft, in: Circle())

            VStack(alignment: .leading, spacing: 3) {
                Text(title)
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(SdColors.foreground)
                Text(detail)
                    .font(.caption)
                    .foregroundStyle(SdColors.mutedForeground)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

// MARK: - Settings Workspace

private struct SettingsWorkspaceView: View {
    @EnvironmentObject private var coordinator: DownloadCoordinator
    let refreshTick: Int
    let onSessionsMutated: () -> Void
    let onOpenLogin: (LoginSite) -> Void

    @State private var sessionStates: [LoginSite: Bool] = [:]
    @State private var showQrScanner = false
    @State private var showPasteSyncAlert = false
    @State private var manualSyncUri = ""
    @State private var isSyncingDesktop = false
    @State private var syncNotice: (isSuccess: Bool, message: String)?
    @FocusState private var isProxyFocused: Bool

    private var loggedInCount: Int {
        sessionStates.values.filter { $0 }.count
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                // Section 1: Accounts & Desktop Sync
                VStack(alignment: .leading, spacing: 8) {
                    sectionHeader("账号与同步")

                    VStack(spacing: 0) {
                        NavigationLink {
                            PlatformAccountsView(
                                sessionStates: $sessionStates,
                                onRefreshSessions: { await refreshSessions() },
                                onSessionsMutated: onSessionsMutated,
                                onOpenLogin: onOpenLogin
                            )
                        } label: {
                            HStack(spacing: 12) {
                                Image(systemName: "person.crop.circle")
                                    .font(.body.weight(.medium))
                                    .foregroundStyle(SdColors.primary)
                                    .frame(width: 32, height: 32)
                                    .background(SdColors.primarySoft, in: Circle())

                                VStack(alignment: .leading, spacing: 2) {
                                    Text("平台登录态")
                                        .font(.subheadline.weight(.medium))
                                        .foregroundStyle(SdColors.foreground)
                                    Text(
                                        loggedInCount > 0
                                            ? "已登录 \(loggedInCount) / \(LoginSite.allCases.count) 个平台"
                                            : "支持 \(LoginSite.allCases.count) 个平台内置浏览器登录"
                                    )
                                    .font(.caption)
                                    .monospacedDigit()
                                    .foregroundStyle(SdColors.mutedForeground)
                                }

                                Spacer()

                                if loggedInCount > 0 {
                                    Circle()
                                        .fill(SdColors.success)
                                        .frame(width: 7, height: 7)
                                }

                                Image(systemName: "chevron.right")
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(SdColors.mutedForeground.opacity(0.7))
                            }
                            .padding(.horizontal, 16)
                            .padding(.vertical, 13)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)

                        Rectangle()
                            .fill(SdColors.hairline)
                            .frame(height: 0.5)
                            .padding(.leading, 60)

                        VStack(alignment: .leading, spacing: 12) {
                            HStack(spacing: 12) {
                                Image(systemName: "qrcode")
                                    .font(.body.weight(.medium))
                                    .foregroundStyle(SdColors.primary)
                                    .frame(width: 32, height: 32)
                                    .background(SdColors.primarySoft, in: Circle())

                                VStack(alignment: .leading, spacing: 2) {
                                    Text("扫码同步桌面登录态")
                                        .font(.subheadline.weight(.medium))
                                        .foregroundStyle(SdColors.foreground)
                                    Text("同一 Wi-Fi 下加密同步电脑端已登录会话")
                                        .font(.caption)
                                        .foregroundStyle(SdColors.mutedForeground)
                                }
                            }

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
                                                .font(.subheadline.weight(.medium))
                                        }
                                    }
                                    .foregroundStyle(SdColors.primaryForeground)
                                    .frame(maxWidth: .infinity)
                                    .frame(minHeight: 40)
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
                                        .font(.subheadline.weight(.medium))
                                        .foregroundStyle(SdColors.foreground)
                                        .padding(.horizontal, 16)
                                        .frame(minHeight: 40)
                                        .background(
                                            SdColors.muted,
                                            in: RoundedRectangle(cornerRadius: SdMetrics.insetRadius, style: .continuous)
                                        )
                                }
                                .buttonStyle(SdPressScaleButtonStyle())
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
                                        in: RoundedRectangle(cornerRadius: SdMetrics.insetRadius, style: .continuous)
                                    )
                            }
                        }
                        .padding(16)
                    }
                    .sdSurface(radius: SdMetrics.cardRadius, elevated: false)
                }

                // Section 2: Network & Proxy
                VStack(alignment: .leading, spacing: 8) {
                    sectionHeader("网络与路由")

                    VStack(spacing: 0) {
                        HStack(spacing: 12) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("国内平台直连")
                                    .font(.subheadline.weight(.medium))
                                    .foregroundStyle(SdColors.foreground)
                                Text("B站、抖音、小红书、微博、快手自动绕过代理")
                                    .font(.caption)
                                    .foregroundStyle(SdColors.mutedForeground)
                            }
                            Spacer(minLength: 8)
                            Toggle("", isOn: $coordinator.cnDirectEnabled)
                                .labelsHidden()
                                .tint(SdColors.primary)
                        }
                        .padding(.horizontal, 16)
                        .padding(.vertical, 13)

                        Rectangle()
                            .fill(SdColors.hairline)
                            .frame(height: 0.5)
                            .padding(.leading, 16)

                        VStack(alignment: .leading, spacing: 8) {
                            Text("HTTP / SOCKS5 代理地址")
                                .font(.subheadline.weight(.medium))
                                .foregroundStyle(SdColors.foreground)

                            HStack(spacing: 8) {
                                TextField(
                                    "",
                                    text: $coordinator.proxy,
                                    prompt: Text("留空则直连，如 http://127.0.0.1:7890")
                                        .foregroundColor(SdColors.mutedForeground.opacity(0.75))
                                )
                                .font(.subheadline)
                                .foregroundStyle(SdColors.foreground)
                                .tint(SdColors.primary)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                .keyboardType(.URL)
                                .submitLabel(.done)
                                .focused($isProxyFocused)
                                .onSubmit {
                                    isProxyFocused = false
                                    SdKeyboard.dismiss()
                                }

                                if !coordinator.proxy.isEmpty {
                                    Button {
                                        coordinator.proxy = ""
                                    } label: {
                                        Image(systemName: "xmark.circle.fill")
                                            .font(.subheadline)
                                            .foregroundStyle(SdColors.mutedForeground.opacity(0.65))
                                    }
                                    .buttonStyle(.plain)
                                }
                            }
                            .padding(.horizontal, 12)
                            .padding(.vertical, 11)
                            .background(
                                SdColors.muted,
                                in: RoundedRectangle(cornerRadius: SdMetrics.insetRadius, style: .continuous)
                            )
                        }
                        .padding(16)
                    }
                    .sdSurface(radius: SdMetrics.cardRadius, elevated: false)
                }

                Text("Rust sd-core 本地解析引擎 · 零外部服务器依赖")
                    .font(.caption2)
                    .foregroundStyle(SdColors.mutedForeground.opacity(0.85))
                    .frame(maxWidth: .infinity, alignment: .center)
                    .padding(.top, 4)
            }
            .padding(.horizontal, SdMetrics.screenPadding)
            .padding(.top, 8)
            .padding(.bottom, 28)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(SdColors.background.ignoresSafeArea())
        .contentShape(Rectangle())
        .onTapGesture {
            isProxyFocused = false
            SdKeyboard.dismiss()
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if isProxyFocused {
                SdKeyboardDoneBar {
                    isProxyFocused = false
                    SdKeyboard.dismiss()
                }
                .transition(.opacity.combined(with: .move(edge: .bottom)))
            }
        }
        .animation(.easeOut(duration: 0.18), value: isProxyFocused)
        .task(id: refreshTick) {
            await refreshSessions()
        }
        .task(id: coordinator.pendingCookieSyncUri) {
            if let uri = coordinator.pendingCookieSyncUri, !uri.isEmpty {
                coordinator.pendingCookieSyncUri = nil
                await runDesktopSync(rawUri: uri)
            }
        }
        .fullScreenCover(isPresented: $showQrScanner) {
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
    }

    private func sectionHeader(_ title: String) -> some View {
        Text(title)
            .font(.caption.weight(.semibold))
            .foregroundStyle(SdColors.mutedForeground)
            .padding(.horizontal, 6)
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

// MARK: - Dedicated Platform Accounts Screen (Native Pushed Detail)

private struct PlatformAccountsView: View {
    @Binding var sessionStates: [LoginSite: Bool]
    let onRefreshSessions: () async -> Void
    let onSessionsMutated: () -> Void
    let onOpenLogin: (LoginSite) -> Void

    @State private var sitePendingClear: LoginSite?
    @State private var showClearAllConfirm = false

    private var hasAnySession: Bool {
        sessionStates.values.contains(true)
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                VStack(spacing: 0) {
                    ForEach(Array(LoginSite.allCases.enumerated()), id: \.element.id) { index, site in
                        let hasSession = sessionStates[site] ?? false
                        HStack(spacing: 12) {
                            Button {
                                SdHaptics.selection()
                                onOpenLogin(site)
                            } label: {
                                HStack(spacing: 12) {
                                    if let meta = PlatformMeta.detect(from: site.platformKey) {
                                        PlatformDot(meta: meta, size: 8)
                                    }

                                    Text(site.displayName)
                                        .font(.subheadline.weight(.medium))
                                        .foregroundStyle(SdColors.foreground)
                                        .lineLimit(1)

                                    Spacer(minLength: 8)

                                    if hasSession {
                                        HStack(spacing: 5) {
                                            Circle()
                                                .fill(SdColors.success)
                                                .frame(width: 6, height: 6)
                                            Text("已登录")
                                                .font(.caption.weight(.medium))
                                                .foregroundStyle(SdColors.success)
                                        }
                                    } else {
                                        Text("登录")
                                            .font(.caption)
                                            .foregroundStyle(SdColors.mutedForeground)
                                    }
                                }
                                .frame(minHeight: 50)
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)

                            if hasSession {
                                Button {
                                    SdHaptics.light()
                                    sitePendingClear = site
                                } label: {
                                    Text("清除")
                                        .font(.caption.weight(.medium))
                                        .foregroundStyle(SdColors.destructive)
                                        .padding(.horizontal, 10)
                                        .padding(.vertical, 5)
                                        .background(SdColors.destructiveSoft, in: Capsule())
                                }
                                .buttonStyle(.plain)
                                .accessibilityLabel("清除\(site.displayName)登录态")
                            } else {
                                Image(systemName: "chevron.right")
                                    .font(.caption2.weight(.semibold))
                                    .foregroundStyle(SdColors.mutedForeground.opacity(0.65))
                            }
                        }
                        .padding(.horizontal, 16)

                        if index < LoginSite.allCases.count - 1 {
                            Rectangle()
                                .fill(SdColors.hairline)
                                .frame(height: 0.5)
                                .padding(.leading, 36)
                        }
                    }
                }
                .sdSurface(radius: SdMetrics.cardRadius, elevated: false)

                Text("点击任意平台可打开内置浏览器登录或完成人机验证，Cookie 仅保存在本机。")
                    .font(.caption)
                    .foregroundStyle(SdColors.mutedForeground)
                    .padding(.horizontal, 6)
            }
            .padding(.horizontal, SdMetrics.screenPadding)
            .padding(.top, 12)
            .padding(.bottom, 28)
        }
        .background(SdColors.background.ignoresSafeArea())
        .navigationTitle("平台登录态")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if hasAnySession {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("清除全部", role: .destructive) {
                        SdHaptics.light()
                        showClearAllConfirm = true
                    }
                    .font(.subheadline)
                    .foregroundStyle(SdColors.destructive)
                }
            }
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
                    await onRefreshSessions()
                    onSessionsMutated()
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
                    await onRefreshSessions()
                    onSessionsMutated()
                }
            }
            Button("取消", role: .cancel) {}
        } message: {
            Text("将清空内置浏览器中的所有平台 Cookie 与本地存储数据。")
        }
    }
}
