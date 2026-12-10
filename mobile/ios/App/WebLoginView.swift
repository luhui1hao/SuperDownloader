import SwiftUI
import WebKit

enum LoginSite: String, CaseIterable, Identifiable {
    case bilibili = "https://passport.bilibili.com/login"
    case youtube = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https://www.youtube.com/"
    case douyin = "https://www.douyin.com/"
    case xiaohongshu = "https://www.xiaohongshu.com/login"
    case x = "https://x.com/i/flow/login"
    case instagram = "https://www.instagram.com/accounts/login/"
    case threads = "https://www.threads.net/login"
    case weibo = "https://passport.weibo.cn/signin/login"
    case tiktok = "https://www.tiktok.com/login"
    case kuaishou = "https://www.kuaishou.com/"
    case pinterest = "https://www.pinterest.com/login/"
    case reddit = "https://www.reddit.com/login/"

    var id: String { rawValue }

    var displayName: String {
        switch self {
        case .bilibili: return "哔哩哔哩 (B站)"
        case .youtube: return "YouTube"
        case .douyin: return "抖音"
        case .xiaohongshu: return "小红书"
        case .x: return "X (Twitter)"
        case .instagram: return "Instagram"
        case .threads: return "Threads"
        case .weibo: return "微博"
        case .tiktok: return "TikTok"
        case .kuaishou: return "快手"
        case .pinterest: return "Pinterest"
        case .reddit: return "Reddit"
        }
    }

    var shortName: String {
        switch self {
        case .bilibili: return "B站"
        case .x: return "X"
        default: return displayName
        }
    }

    var platformKey: String {
        switch self {
        case .bilibili: return "bilibili"
        case .youtube: return "youtube"
        case .douyin: return "douyin"
        case .xiaohongshu: return "xiaohongshu"
        case .x: return "twitter"
        case .instagram: return "instagram"
        case .threads: return "threads"
        case .weibo: return "weibo"
        case .tiktok: return "tiktok"
        case .kuaishou: return "kuaishou"
        case .pinterest: return "pinterest"
        case .reddit: return "reddit"
        }
    }

    /// Sites whose mobile H5 pages hide web login behind an "Open App" interstitial
    /// and therefore must load with a desktop User-Agent & desktop viewport mode.
    var prefersDesktopWeb: Bool {
        switch self {
        case .bilibili, .douyin, .xiaohongshu, .kuaishou:
            return true
        case .youtube, .x, .instagram, .threads, .weibo, .tiktok, .pinterest, .reddit:
            return false
        }
    }

    /// Browser-standard User-Agent so third-party OAuth providers (e.g. Google / Apple)
    /// do not block sign-in popups with `403: disallowed_useragent`.
    var preferredUserAgent: String {
        if prefersDesktopWeb {
            return "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
        }
        let systemVersion = UIDevice.current.systemVersion
        let versionParts = systemVersion.split(separator: ".")
        let majorMinor = versionParts.prefix(2).joined(separator: ".")
        let versionUnderscore = systemVersion.replacingOccurrences(of: ".", with: "_")
        if UIDevice.current.userInterfaceIdiom == .pad {
            return "Mozilla/5.0 (iPad; CPU OS \(versionUnderscore) like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/\(majorMinor) Mobile/15E148 Safari/604.1"
        }
        return "Mozilla/5.0 (iPhone; CPU iPhone OS \(versionUnderscore) like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/\(majorMinor) Mobile/15E148 Safari/604.1"
    }

    /// Cookie domains that carry authenticated session cookies for this site.
    var authCookieDomains: [String] {
        switch self {
        case .bilibili: return ["bilibili.com"]
        case .youtube: return ["youtube.com", "google.com"]
        case .douyin: return ["douyin.com", "iesdouyin.com"]
        case .xiaohongshu: return ["xiaohongshu.com"]
        case .x: return ["x.com", "twitter.com"]
        case .instagram: return ["instagram.com"]
        case .threads: return ["threads.net", "threads.com"]
        case .weibo: return ["weibo.cn", "weibo.com"]
        case .tiktok: return ["tiktok.com"]
        case .kuaishou: return ["kuaishou.com", "gifshow.com"]
        case .pinterest: return ["pinterest.com"]
        case .reddit: return ["reddit.com"]
        }
    }

    /// Returns true only when `name=value` is a real logged-in auth cookie (not a guest/tracking cookie).
    func isAuthenticatedCookie(name: String, value: String) -> Bool {
        let trimmedValue = value.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmedValue.isEmpty else { return false }
        switch self {
        case .bilibili:
            return name == "SESSDATA"
        case .youtube:
            return name == "SAPISID" || name == "__Secure-1PSID" || name == "__Secure-3PSID" || name == "SID"
        case .xiaohongshu:
            // Xiaohongshu sets a guest `web_session` prefixed with `0300` before login;
            // authenticated sessions use non-guest tokens (e.g. `0400...`).
            return name == "web_session" && !trimmedValue.hasPrefix("0300")
        case .douyin:
            return name == "sessionid" || name == "sessionid_ss"
        case .x:
            return name == "auth_token"
        case .instagram, .threads:
            return name == "sessionid"
        case .weibo:
            return name == "SUB"
        case .tiktok:
            return name == "sessionid" || name == "sessionid_ss" || name == "sid_tt"
        case .kuaishou:
            return name == "kuaishou.server.web_st" || name == "passToken" || name == "userId"
        case .pinterest:
            return name == "_auth" && trimmedValue == "1"
        case .reddit:
            if name == "reddit_session" {
                return true
            }
            if name == "token_v2" {
                return Self.isAuthenticatedRedditToken(trimmedValue)
            }
            return false
        }
    }

    func matchesAuthDomain(_ cookieDomain: String) -> Bool {
        let domain = cookieDomain.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "."))
        return authCookieDomains.contains { target in
            domain == target || domain.hasSuffix(".\(target)")
        }
    }

    private static func isAuthenticatedRedditToken(_ token: String) -> Bool {
        let parts = token.split(separator: ".", omittingEmptySubsequences: false)
        guard parts.count == 3 else { return false }
        var base64 = String(parts[1])
            .replacingOccurrences(of: "-", with: "+")
            .replacingOccurrences(of: "_", with: "/")
        let remainder = base64.count % 4
        if remainder > 0 {
            base64 += String(repeating: "=", count: 4 - remainder)
        }
        guard let data = Data(base64Encoded: base64),
              let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            return false
        }
        if let exp = (json["exp"] as? NSNumber)?.doubleValue, exp <= Date().timeIntervalSince1970 {
            return false
        }
        guard let sub = json["sub"] as? String else { return false }
        let normalizedSub = sub.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return !normalizedSub.isEmpty && normalizedSub != "loid" && normalizedSub != "loggedout"
    }

    var cookieDomains: [String] {
        switch self {
        case .bilibili: return ["bilibili.com", "b23.tv"]
        case .youtube: return ["youtube.com", "google.com", "googleusercontent.com"]
        case .douyin: return ["douyin.com", "iesdouyin.com", "bytedance.com"]
        case .xiaohongshu: return ["xiaohongshu.com", "xhscdn.com"]
        case .x: return ["x.com", "twitter.com"]
        case .instagram: return ["instagram.com"]
        case .threads: return ["threads.net", "threads.com"]
        case .weibo: return ["weibo.cn", "weibo.com", "sina.com.cn"]
        case .tiktok: return ["tiktok.com"]
        case .kuaishou: return ["kuaishou.com", "gifshow.com", "chenzhongtech.com"]
        case .pinterest: return ["pinterest.com", "pin.it"]
        case .reddit: return ["reddit.com"]
        }
    }

    static func detect(input: String, error: String) -> LoginSite? {
        let combined = "\(input) \(error)".lowercased()
        if combined.contains("bilibili") || combined.contains("b23.tv") || combined.contains("b站") || combined.contains("哔哩哔哩") {
            return .bilibili
        }
        if combined.contains("youtube") || combined.contains("youtu.be") {
            return .youtube
        }
        if combined.contains("douyin") || combined.contains("抖音") {
            return .douyin
        }
        if combined.contains("xiaohongshu") || combined.contains("xhslink") || combined.contains("小红书") {
            return .xiaohongshu
        }
        if combined.contains("x.com") || combined.contains("twitter.com") || combined.contains("登录 x") {
            return .x
        }
        if combined.contains("threads.net") || combined.contains("threads.com") || combined.contains("threads") {
            return .threads
        }
        if combined.contains("weibo") || combined.contains("微博") {
            return .weibo
        }
        if combined.contains("tiktok") {
            return .tiktok
        }
        if combined.contains("kuaishou") || combined.contains("gifshow") || combined.contains("chenzhongtech") || combined.contains("快手") {
            return .kuaishou
        }
        if combined.contains("pinterest") || combined.contains("pin.it") {
            return .pinterest
        }
        if combined.contains("reddit") {
            return .reddit
        }
        if combined.contains("instagram") || combined.contains("instagr.am") {
            return .instagram
        }
        return nil
    }
}

struct WebLoginSheet: View {
    @Environment(\.dismiss) private var dismiss
    let site: LoginSite
    var onDone: (() -> Void)? = nil

    @State private var isLoading = true
    @State private var loginDetected = false
    @State private var hasPopup = false
    @State private var reloadTrigger = 0
    @State private var closePopupTrigger = 0

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                Button {
                    if hasPopup {
                        closePopupTrigger += 1
                    } else {
                        finishLogin()
                    }
                } label: {
                    Image(systemName: "chevron.left")
                        .font(.body.weight(.semibold))
                        .foregroundStyle(SdColors.foreground)
                        .frame(width: 36, height: 36)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(hasPopup ? "关闭弹窗" : "返回")

                Text(hasPopup ? "\(site.shortName) · 第三方授权登录" : "\(site.shortName) · 登录与验证")
                    .font(.callout.weight(.semibold))
                    .foregroundStyle(SdColors.foreground)
                    .lineLimit(1)

                Spacer()

                Button {
                    reloadTrigger += 1
                } label: {
                    Image(systemName: "arrow.clockwise")
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(SdColors.mutedForeground)
                        .frame(width: 34, height: 34)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("刷新页面")

                Button {
                    SdHaptics.light()
                    finishLogin()
                } label: {
                    Text(loginDetected ? "保存并完成" : "完成")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(SdColors.primaryForeground)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 7)
                        .background(
                            loginDetected ? SdColors.success : SdColors.primary,
                            in: RoundedRectangle(cornerRadius: 10, style: .continuous)
                        )
                }
                .buttonStyle(SdPressScaleButtonStyle())
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .background(SdColors.background)

            if loginDetected {
                HStack(spacing: 8) {
                    Image(systemName: "checkmark.circle.fill")
                        .font(.caption)
                        .foregroundStyle(SdColors.success)
                    Text("已检测到 \(site.shortName) 登录态，点右上角即可保存返回")
                        .font(.caption)
                        .foregroundStyle(SdColors.success)
                    Spacer()
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 8)
                .background(SdColors.successSoft)
                .transition(.move(edge: .top).combined(with: .opacity))
            }

            ZStack(alignment: .leading) {
                Rectangle()
                    .fill(SdColors.border)
                    .frame(height: 1)

                if isLoading {
                    EditorialProgressBar(progress: nil)
                        .frame(height: 2)
                }
            }

            SiteWebView(
                site: site,
                reloadTrigger: reloadTrigger,
                closePopupTrigger: closePopupTrigger,
                onLoadingChange: { loading in
                    isLoading = loading
                },
                onPopupStateChange: { open in
                    hasPopup = open
                },
                onAuthCookieDetected: {
                    if !loginDetected {
                        withAnimation(.easeOut(duration: 0.2)) {
                            loginDetected = true
                        }
                        SdHaptics.light()
                    }
                }
            )
            .ignoresSafeArea(edges: .bottom)
        }
        .background(SdColors.background)
        .task {
            while !Task.isCancelled && !loginDetected {
                try? await Task.sleep(nanoseconds: 2_000_000_000)
                if await hasAuthenticatedCookie(for: site) {
                    withAnimation(.easeOut(duration: 0.2)) {
                        loginDetected = true
                    }
                    SdHaptics.light()
                    break
                }
            }
        }
    }

    private func hasAuthenticatedCookie(for site: LoginSite) async -> Bool {
        await IosPlatformBridge.hasAuthenticatedSession(
            forDomains: site.authCookieDomains,
            matching: site.isAuthenticatedCookie
        )
    }

    private func finishLogin() {
        Task {
            await IosPlatformBridge.syncCookiesToAppGroupAsync()
            onDone?()
            dismiss()
        }
    }
}

private struct SiteWebView: UIViewRepresentable {
    let site: LoginSite
    let reloadTrigger: Int
    let closePopupTrigger: Int
    let onLoadingChange: (Bool) -> Void
    let onPopupStateChange: (Bool) -> Void
    let onAuthCookieDetected: () -> Void

    func makeCoordinator() -> Coordinator {
        Coordinator(
            site: site,
            onLoadingChange: onLoadingChange,
            onPopupStateChange: onPopupStateChange,
            onAuthCookieDetected: onAuthCookieDetected
        )
    }

    func makeUIView(context: Context) -> UIView {
        let container = UIView(frame: .zero)
        container.backgroundColor = .systemBackground

        let config = WKWebViewConfiguration()
        config.websiteDataStore = .default()
        config.allowsInlineMediaPlayback = true
        config.preferences.javaScriptCanOpenWindowsAutomatically = true
        config.defaultWebpagePreferences.allowsContentJavaScript = true
        if site.prefersDesktopWeb {
            config.defaultWebpagePreferences.preferredContentMode = .desktop
        }

        let webView = WKWebView(frame: .zero, configuration: config)
        webView.translatesAutoresizingMaskIntoConstraints = false
        webView.navigationDelegate = context.coordinator
        webView.uiDelegate = context.coordinator
        webView.allowsBackForwardNavigationGestures = true
        webView.customUserAgent = site.preferredUserAgent

        container.addSubview(webView)
        NSLayoutConstraint.activate([
            webView.topAnchor.constraint(equalTo: container.topAnchor),
            webView.bottomAnchor.constraint(equalTo: container.bottomAnchor),
            webView.leadingAnchor.constraint(equalTo: container.leadingAnchor),
            webView.trailingAnchor.constraint(equalTo: container.trailingAnchor),
        ])

        context.coordinator.containerView = container
        context.coordinator.primaryWebView = webView

        if let url = URL(string: site.rawValue) {
            webView.load(URLRequest(url: url))
        }
        return container
    }

    func updateUIView(_ uiView: UIView, context: Context) {
        if context.coordinator.lastReloadTrigger != reloadTrigger {
            context.coordinator.lastReloadTrigger = reloadTrigger
            context.coordinator.reloadActiveWebView()
        }
        if context.coordinator.lastClosePopupTrigger != closePopupTrigger {
            context.coordinator.lastClosePopupTrigger = closePopupTrigger
            context.coordinator.closeTopPopup()
        }
    }

    static func dismantleUIView(_ uiView: UIView, coordinator: Coordinator) {
        coordinator.teardown()
    }

    final class Coordinator: NSObject, WKNavigationDelegate, WKUIDelegate {
        private static let allowedSchemes: Set<String> = [
            "http", "https", "about", "blob", "data", "javascript",
        ]

        let site: LoginSite
        let onLoadingChange: (Bool) -> Void
        let onPopupStateChange: (Bool) -> Void
        let onAuthCookieDetected: () -> Void
        var lastReloadTrigger = 0
        var lastClosePopupTrigger = 0

        weak var containerView: UIView?
        weak var primaryWebView: WKWebView?
        private var popupWebViews: [WKWebView] = []

        init(
            site: LoginSite,
            onLoadingChange: @escaping (Bool) -> Void,
            onPopupStateChange: @escaping (Bool) -> Void,
            onAuthCookieDetected: @escaping () -> Void
        ) {
            self.site = site
            self.onLoadingChange = onLoadingChange
            self.onPopupStateChange = onPopupStateChange
            self.onAuthCookieDetected = onAuthCookieDetected
        }

        func reloadActiveWebView() {
            guard let active = popupWebViews.last ?? primaryWebView else { return }
            if active.url != nil {
                active.reload()
            } else if active === primaryWebView, let url = URL(string: site.rawValue) {
                active.load(URLRequest(url: url))
            }
        }

        func closeTopPopup() {
            guard let popup = popupWebViews.popLast() else { return }
            popup.stopLoading()
            popup.navigationDelegate = nil
            popup.uiDelegate = nil
            popup.removeFromSuperview()
            onPopupStateChange(!popupWebViews.isEmpty)
            onLoadingChange(false)
            if let primaryWebView {
                checkAuthCookies(in: primaryWebView)
            }
        }

        func teardown() {
            for popup in popupWebViews {
                popup.stopLoading()
                popup.navigationDelegate = nil
                popup.uiDelegate = nil
                popup.removeFromSuperview()
            }
            popupWebViews.removeAll()
            primaryWebView?.stopLoading()
            primaryWebView?.navigationDelegate = nil
            primaryWebView?.uiDelegate = nil
        }

        // MARK: - WKUIDelegate (OAuth / window.open popups such as Google & Apple Sign-In)

        func webView(
            _ webView: WKWebView,
            createWebViewWith configuration: WKWebViewConfiguration,
            for navigationAction: WKNavigationAction,
            windowFeatures: WKWindowFeatures
        ) -> WKWebView? {
            if let scheme = navigationAction.request.url?.scheme?.lowercased(),
               !Self.allowedSchemes.contains(scheme) {
                return nil
            }
            guard let container = containerView else { return nil }

            // Reuse WebKit's provided `configuration` so `window.opener` and `postMessage`
            // keep working between the OAuth popup (e.g. accounts.google.com) and X.
            let popup = WKWebView(frame: container.bounds, configuration: configuration)
            popup.translatesAutoresizingMaskIntoConstraints = false
            popup.navigationDelegate = self
            popup.uiDelegate = self
            popup.allowsBackForwardNavigationGestures = true
            popup.customUserAgent = webView.customUserAgent ?? site.preferredUserAgent

            container.addSubview(popup)
            NSLayoutConstraint.activate([
                popup.topAnchor.constraint(equalTo: container.topAnchor),
                popup.bottomAnchor.constraint(equalTo: container.bottomAnchor),
                popup.leadingAnchor.constraint(equalTo: container.leadingAnchor),
                popup.trailingAnchor.constraint(equalTo: container.trailingAnchor),
            ])

            popupWebViews.append(popup)
            onPopupStateChange(true)
            onLoadingChange(true)
            return popup
        }

        func webViewDidClose(_ webView: WKWebView) {
            if let index = popupWebViews.firstIndex(of: webView) {
                popupWebViews.remove(at: index)
                webView.stopLoading()
                webView.navigationDelegate = nil
                webView.uiDelegate = nil
                webView.removeFromSuperview()
                onPopupStateChange(!popupWebViews.isEmpty)
                onLoadingChange(false)
                if let primaryWebView {
                    checkAuthCookies(in: primaryWebView)
                }
            }
        }

        // MARK: - WKNavigationDelegate

        func webView(
            _ webView: WKWebView,
            decidePolicyFor navigationAction: WKNavigationAction,
            decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
        ) {
            // Keep login inside the built-in browser; prevent "Open in App" custom scheme redirects.
            if let scheme = navigationAction.request.url?.scheme?.lowercased(),
               !Self.allowedSchemes.contains(scheme) {
                decisionHandler(.cancel)
                return
            }
            decisionHandler(.allow)
        }

        func webView(_ webView: WKWebView, didStartProvisionalNavigation navigation: WKNavigation!) {
            onLoadingChange(true)
        }

        func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
            onLoadingChange(false)
            checkAuthCookies(in: webView)
        }

        func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
            onLoadingChange(false)
        }

        func webView(
            _ webView: WKWebView,
            didFailProvisionalNavigation navigation: WKNavigation!,
            withError error: Error
        ) {
            onLoadingChange(false)
        }

        private func checkAuthCookies(in webView: WKWebView) {
            let now = Date()
            webView.configuration.websiteDataStore.httpCookieStore.getAllCookies { [site, onAuthCookieDetected] cookies in
                let matched = cookies.contains { cookie in
                    if let expiresDate = cookie.expiresDate, expiresDate <= now {
                        return false
                    }
                    return site.matchesAuthDomain(cookie.domain)
                        && site.isAuthenticatedCookie(name: cookie.name, value: cookie.value)
                }
                if matched {
                    DispatchQueue.main.async {
                        onAuthCookieDetected()
                    }
                }
            }
        }
    }
}
