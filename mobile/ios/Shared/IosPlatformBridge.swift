import AVFoundation
import Foundation
import WebKit

/// Native iOS implementation of `sd-core`'s `PlatformBridge`.
///
/// Handles:
/// 1. Reading login cookies from the shared `WKWebsiteDataStore`
/// 2. Running an offscreen `WKWebView` when a site requires JS execution / anti-bot fallback
/// 3. Losslessly muxing separate H.264/HEVC + AAC tracks via `AVMutableComposition`
final class IosPlatformBridge: FfiPlatformBridge, @unchecked Sendable {
    static let appGroupId = "group.com.luhui.superdownloader"
    static let cookieCacheKey = "sd_shared_cookies_by_domain"

    static var sharedDefaults: UserDefaults {
        if FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: appGroupId) != nil,
           let groupDefaults = UserDefaults(suiteName: appGroupId) {
            return groupDefaults
        }
        return .standard
    }

    func getCookies(url: String) async -> String? {
        guard let targetUrl = URL(string: url), let host = targetUrl.host?.lowercased() else {
            return nil
        }

        // First read live WKHTTPCookieStore on the MainActor.
        let webCookies: String? = await MainActor.run {
            return nil // Populated via async continuation below.
        }
        _ = webCookies

        let liveHeader = await readWebKitCookies(forHost: host)
        if let liveHeader, !liveHeader.isEmpty {
            return liveHeader
        }

        // Fallback to App Group snapshot (allows Share Extension to reuse main app login cookies).
        if let map = Self.sharedDefaults.dictionary(forKey: Self.cookieCacheKey) as? [String: String] {
            for (domain, cookieHeader) in map {
                let cleanDomain = domain.trimmingCharacters(in: CharacterSet(charactersIn: "."))
                if host == cleanDomain || host.hasSuffix(".\(cleanDomain)") {
                    return cookieHeader
                }
            }
        }
        return nil
    }

    func fetchViaWebview(url: String, script: String) async throws -> String {
        guard let targetUrl = URL(string: url) else {
            throw FfiError.InvalidUrl(reason: "Invalid WebView URL: \(url)")
        }

        return try await MainActor.run {
            let runner = OffscreenWebViewRunner()
            return runner
        }.run(url: targetUrl, script: script)
    }

    func muxVideoAudio(videoPath: String, audioPath: String, outputPath: String) async throws {
        let videoUrl = URL(fileURLWithPath: videoPath)
        let audioUrl = URL(fileURLWithPath: audioPath)
        let outputUrl = URL(fileURLWithPath: outputPath)

        let composition = AVMutableComposition()
        let videoAsset = AVURLAsset(url: videoUrl)
        let audioAsset = AVURLAsset(url: audioUrl)

        let videoTracks = try await videoAsset.loadTracks(withMediaType: .video)
        let audioTracks = try await audioAsset.loadTracks(withMediaType: .audio)

        guard let sourceVideo = videoTracks.first else {
            throw FfiError.Parse(reason: "Video stream contained no playable video track")
        }

        let videoDuration = try await videoAsset.load(.duration)
        if let compVideo = composition.addMutableTrack(
            withMediaType: .video,
            preferredTrackID: kCMPersistentTrackID_Invalid
        ) {
            try compVideo.insertTimeRange(
                CMTimeRange(start: .zero, duration: videoDuration),
                of: sourceVideo,
                at: .zero
            )
            compVideo.preferredTransform = try await sourceVideo.load(.preferredTransform)
        }

        if let sourceAudio = audioTracks.first,
           let compAudio = composition.addMutableTrack(
               withMediaType: .audio,
               preferredTrackID: kCMPersistentTrackID_Invalid
           ) {
            let audioDuration = try await audioAsset.load(.duration)
            let targetDuration = CMTimeMinimum(videoDuration, audioDuration)
            try compAudio.insertTimeRange(
                CMTimeRange(start: .zero, duration: targetDuration),
                of: sourceAudio,
                at: .zero
            )
        }

        if FileManager.default.fileExists(atPath: outputUrl.path) {
            try FileManager.default.removeItem(at: outputUrl)
        }

        guard let exporter = AVAssetExportSession(
            asset: composition,
            presetName: AVAssetExportPresetPassthrough
        ) else {
            throw FfiError.Io(reason: "Failed to create AVAssetExportSession")
        }

        exporter.outputURL = outputUrl
        exporter.outputFileType = .mp4
        exporter.shouldOptimizeForNetworkUse = true

        await exporter.export()

        switch exporter.status {
        case .completed:
            return
        case .cancelled:
            throw FfiError.Cancelled
        default:
            let message = exporter.error?.localizedDescription ?? "Unknown AVAssetExportSession failure"
            throw FfiError.Io(reason: "Lossless mux failed: \(message)")
        }
    }

    /// Snapshots cookies from `WKWebsiteDataStore` into App Group UserDefaults so the
    /// Share Extension can seamlessly access signed-in sessions.
    static func syncCookiesToAppGroup() {
        Task {
            await syncCookiesToAppGroupAsync()
        }
    }

    static func syncCookiesToAppGroupAsync() async {
        let now = Date()
        let cookies = await MainActor.run {
            WKWebsiteDataStore.default().httpCookieStore
        }.allCookiesAsync()
        var grouped: [String: [String]] = [:]
        for cookie in cookies {
            if let expiresDate = cookie.expiresDate, expiresDate <= now {
                continue
            }
            let domain = cookie.domain.lowercased()
            grouped[domain, default: []].append("\(cookie.name)=\(cookie.value)")
        }
        let flattened = grouped.mapValues { $0.joined(separator: "; ") }
        sharedDefaults.set(flattened, forKey: cookieCacheKey)
    }

    static func hasAuthenticatedSession(
        forDomains domains: [String],
        matching predicate: (String, String) -> Bool
    ) async -> Bool {
        let normalized = domains.map {
            $0.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "."))
        }
        let now = Date()
        let cookies = await MainActor.run {
            WKWebsiteDataStore.default().httpCookieStore
        }.allCookiesAsync()
        return cookies.contains { cookie in
            if let expiresDate = cookie.expiresDate, expiresDate <= now {
                return false
            }
            let domain = cookie.domain.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "."))
            let domainMatches = normalized.contains { target in
                domain == target || domain.hasSuffix(".\(target)")
            }
            return domainMatches && predicate(cookie.name, cookie.value)
        }
    }

    static func clearSession(forDomains domains: [String]) async {
        let normalized = domains.map { $0.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: ".")) }

        await MainActor.run { () -> Void in }
        let store = await MainActor.run { WKWebsiteDataStore.default() }

        let allCookies = await store.httpCookieStore.allCookiesAsync()
        let matchingCookies = allCookies.filter { cookie in
            let d = cookie.domain.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "."))
            return normalized.contains { target in d == target || d.hasSuffix(".\(target)") }
        }
        for cookie in matchingCookies {
            await store.httpCookieStore.deleteCookieAsync(cookie)
        }

        let dataTypes = WKWebsiteDataStore.allWebsiteDataTypes()
        let records = await store.fetchDataRecordsAsync(ofTypes: dataTypes)
        let matchingRecords = records.filter { record in
            let name = record.displayName.lowercased()
            return normalized.contains { target in
                name == target || name.hasSuffix(".\(target)") || target.contains(name)
            }
        }
        if !matchingRecords.isEmpty {
            await store.removeDataAsync(ofTypes: dataTypes, for: matchingRecords)
        }

        if var map = sharedDefaults.dictionary(forKey: cookieCacheKey) as? [String: String] {
            for key in Array(map.keys) {
                let d = key.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "."))
                if normalized.contains(where: { target in d == target || d.hasSuffix(".\(target)") }) {
                    map.removeValue(forKey: key)
                }
            }
            sharedDefaults.set(map, forKey: cookieCacheKey)
        }
    }

    static func clearAllSessions() async {
        let store = await MainActor.run { WKWebsiteDataStore.default() }
        let dataTypes = WKWebsiteDataStore.allWebsiteDataTypes()
        await store.removeAllDataAsync(ofTypes: dataTypes)
        sharedDefaults.removeObject(forKey: cookieCacheKey)
    }

    private func readWebKitCookies(forHost host: String) async -> String? {
        let now = Date()
        return await MainActor.run {
            WKWebsiteDataStore.default().httpCookieStore
        }.allCookiesAsync().compactMap { cookie -> String? in
            if let expiresDate = cookie.expiresDate, expiresDate <= now {
                return nil
            }
            let domain = cookie.domain.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "."))
            guard host == domain || host.hasSuffix(".\(domain)") else { return nil }
            return "\(cookie.name)=\(cookie.value)"
        }.joined(separator: "; ")
    }
}

private extension WKHTTPCookieStore {
    func allCookiesAsync() async -> [HTTPCookie] {
        await withCheckedContinuation { continuation in
            DispatchQueue.main.async {
                self.getAllCookies { cookies in
                    continuation.resume(returning: cookies)
                }
            }
        }
    }

    func deleteCookieAsync(_ cookie: HTTPCookie) async {
        await withCheckedContinuation { continuation in
            DispatchQueue.main.async {
                self.delete(cookie) {
                    continuation.resume()
                }
            }
        }
    }
}

private extension WKWebsiteDataStore {
    func fetchDataRecordsAsync(ofTypes types: Set<String>) async -> [WKWebsiteDataRecord] {
        await withCheckedContinuation { continuation in
            DispatchQueue.main.async {
                self.fetchDataRecords(ofTypes: types) { records in
                    continuation.resume(returning: records)
                }
            }
        }
    }

    func removeDataAsync(ofTypes types: Set<String>, for records: [WKWebsiteDataRecord]) async {
        await withCheckedContinuation { continuation in
            DispatchQueue.main.async {
                self.removeData(ofTypes: types, for: records) {
                    continuation.resume()
                }
            }
        }
    }

    func removeAllDataAsync(ofTypes types: Set<String>) async {
        await withCheckedContinuation { continuation in
            DispatchQueue.main.async {
                self.removeData(ofTypes: types, modifiedSince: .distantPast) {
                    continuation.resume()
                }
            }
        }
    }
}

@MainActor
private final class OffscreenWebViewRunner: NSObject, WKNavigationDelegate {
    private var webView: WKWebView?
    private var continuation: CheckedContinuation<String, Error>?
    private var scriptToRun: String = ""

    func run(url: URL, script: String) async throws -> String {
        self.scriptToRun = script
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .default()
        config.allowsInlineMediaPlayback = true
        config.mediaTypesRequiringUserActionForPlayback = []
        let hookSource = """
        (function(){
          if (window.__SD_HOOKED__) return;
          window.__SD_HOOKED__ = true;
          const origOpen = XMLHttpRequest.prototype.open;
          XMLHttpRequest.prototype.open = function(m, u) { this.__sdUrl = String(u || ''); return origOpen.apply(this, arguments); };
          const origSend = XMLHttpRequest.prototype.send;
          XMLHttpRequest.prototype.send = function() {
            this.addEventListener('load', function() {
              try {
                if (this.__sdUrl && this.__sdUrl.includes('/aweme/v1/web/aweme/detail/') && this.responseText && this.responseText.includes('aweme_detail')) {
                  window.__SD_AWEME_JSON__ = this.responseText;
                }
              } catch (e) {}
            });
            return origSend.apply(this, arguments);
          };
          const origFetch = window.fetch;
          if (origFetch) {
            window.fetch = function(input) {
              const u = typeof input === 'string' ? input : (input && input.url) || '';
              return origFetch.apply(this, arguments).then(function(res) {
                if (u.includes('/aweme/v1/web/aweme/detail/')) {
                  res.clone().text().then(function(t) {
                    if (t && t.includes('aweme_detail')) window.__SD_AWEME_JSON__ = t;
                  }).catch(function(){});
                }
                return res;
              });
            };
          }
        })();
        """
        config.userContentController.addUserScript(
            WKUserScript(source: hookSource, injectionTime: .atDocumentStart, forMainFrameOnly: false)
        )
        let isDesktopWeb = url.absoluteString.contains("www.douyin.com/video/")
            || url.absoluteString.contains("www.douyin.com/note/")
            || url.absoluteString.contains("xiaohongshu.com/explore/")
        if isDesktopWeb {
            config.defaultWebpagePreferences.preferredContentMode = .desktop
        }
        let frame = isDesktopWeb ? CGRect(x: 0, y: 0, width: 1280, height: 720) : CGRect(x: 0, y: 0, width: 390, height: 844)
        let wv = WKWebView(frame: frame, configuration: config)
        if isDesktopWeb {
            wv.customUserAgent = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
        }
        wv.navigationDelegate = self
        self.webView = wv

        return try await withCheckedThrowingContinuation { continuation in
            self.continuation = continuation
            wv.load(URLRequest(url: url, timeoutInterval: 20))
        }
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        pollScript(webView: webView, attempt: 0)
    }

    private func pollScript(webView: WKWebView, attempt: Int) {
        guard continuation != nil else { return }
        let js = scriptToRun.isEmpty ? "document.documentElement.outerHTML" : scriptToRun
        let delay: TimeInterval = attempt == 0 ? 0.6 : 0.4
        DispatchQueue.main.asyncAfter(deadline: .now() + delay) { [weak self] in
            guard let self, self.continuation != nil else { return }
            webView.evaluateJavaScript(js) { result, error in
                if let error {
                    self.finish(with: .failure(FfiError.Parse(reason: error.localizedDescription)))
                    return
                }
                let text = (result as? String) ?? ""
                let isPending = text.isEmpty || text == "__SD_PENDING__"
                if !isPending || attempt >= 20 {
                    self.finish(with: .success(isPending ? "" : text))
                } else {
                    self.pollScript(webView: webView, attempt: attempt + 1)
                }
            }
        }
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        finish(with: .failure(FfiError.Network(reason: error.localizedDescription)))
    }

    func webView(
        _ webView: WKWebView,
        didFailProvisionalNavigation navigation: WKNavigation!,
        withError error: Error
    ) {
        finish(with: .failure(FfiError.Network(reason: error.localizedDescription)))
    }

    private func finish(with result: Result<String, Error>) {
        guard let continuation = self.continuation else { return }
        self.continuation = nil
        self.webView = nil
        continuation.resume(with: result)
    }
}
