import CryptoKit
import Foundation
import WebKit

struct CookieSyncParams {
    let host: String
    let port: Int
    let token: String
    let keyData: Data
}

struct CookieSyncResult {
    let platforms: [String]
    let displayNames: [String]
    let cookieCount: Int
}

enum CookieSyncError: LocalizedError {
    case invalidQr(String)
    case network(String)
    case decryptFailed
    case emptyPayload

    var errorDescription: String? {
        switch self {
        case .invalidQr(let msg): return msg
        case .network(let msg): return msg
        case .decryptFailed: return "解密同步数据失败，请在桌面端重新生成二维码"
        case .emptyPayload: return "桌面端未包含可导入的有效 Cookie"
        }
    }
}

private struct EncryptedSyncEnvelope: Decodable {
    let version: Int
    let nonce: String
    let ciphertext: String
}

private struct SyncCookieEntry: Decodable {
    let domain: String
    let path: String
    let name: String
    let value: String
    let secure: Bool
    let httpOnly: Bool
    let expires: UInt64
}

private struct SyncSitePayload: Decodable {
    let platform: String
    let displayName: String
    let cookies: [SyncCookieEntry]
}

private struct MobileCookieSyncBundle: Decodable {
    let version: Int
    let createdAt: UInt64
    let sites: [SyncSitePayload]
}

private struct ServerErrorResponse: Decodable {
    let error: String?
}

/// Fetches an AES-256-GCM encrypted cookie bundle from the desktop SuperDownloader app over LAN
/// and imports every cookie into `WKWebsiteDataStore.default().httpCookieStore` + App Group cache.
enum CookieSyncClient {
    static func isCookieSyncUri(_ raw: String?) -> Bool {
        guard let trimmed = raw?.trimmingCharacters(in: .whitespacesAndNewlines) else { return false }
        return trimmed.lowercased().hasPrefix("superdownloader://cookie-sync")
    }

    static func parseSyncUri(_ raw: String) throws -> CookieSyncParams {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let components = URLComponents(string: trimmed),
              components.scheme?.lowercased() == "superdownloader",
              components.host?.lowercased() == "cookie-sync" else {
            throw CookieSyncError.invalidQr("不是有效的 SuperDownloader 登录同步二维码")
        }

        let items = Dictionary(
            (components.queryItems ?? []).compactMap { item -> (String, String)? in
                guard let value = item.value else { return nil }
                return (item.name, value)
            },
            uniquingKeysWith: { _, latest in latest }
        )

        let version = Int(items["v"] ?? "1") ?? 1
        guard version == 1 else {
            throw CookieSyncError.invalidQr("不支持的同步协议版本 (v=\(version))，请更新应用")
        }

        guard let host = items["h"]?.trimmingCharacters(in: .whitespacesAndNewlines), !host.isEmpty,
              let portStr = items["p"], let port = Int(portStr), (1...65535).contains(port),
              let token = items["t"]?.trimmingCharacters(in: .whitespacesAndNewlines), !token.isEmpty,
              let keyB64 = items["k"]?.trimmingCharacters(in: .whitespacesAndNewlines), !keyB64.isEmpty else {
            throw CookieSyncError.invalidQr("同步二维码参数不完整，请在桌面端重新生成")
        }

        guard let keyData = decodeBase64Url(keyB64), keyData.count == 32 else {
            throw CookieSyncError.invalidQr("同步密钥格式无效")
        }

        return CookieSyncParams(host: host, port: port, token: token, keyData: keyData)
    }

    static func syncFromDesktop(rawUri: String) async throws -> CookieSyncResult {
        let params = try parseSyncUri(rawUri)
        let bundle = try await fetchAndDecryptBundle(params: params)
        return try await importBundleToWebKit(bundle)
    }

    private static func fetchAndDecryptBundle(params: CookieSyncParams) async throws -> MobileCookieSyncBundle {
        var components = URLComponents()
        components.scheme = "http"
        components.host = params.host
        components.port = params.port
        components.path = "/cookie-sync"
        components.queryItems = [URLQueryItem(name: "t", value: params.token)]

        guard let url = components.url else {
            throw CookieSyncError.invalidQr("同步地址无效")
        }

        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 8
        config.timeoutIntervalForResource = 12
        // Bypass system/custom HTTP proxies so LAN sync works directly over Wi-Fi.
        config.connectionProxyDictionary = [:]
        let session = URLSession(configuration: config)
        defer { session.finishTasksAndInvalidate() }

        let data: Data
        let response: URLResponse
        do {
            (data, response) = try await session.data(from: url)
        } catch {
            throw CookieSyncError.network(
                "无法连接桌面端 (\(params.host):\(params.port))，请确认手机与电脑在同一 Wi-Fi 局域网且桌面端二维码仍开启"
            )
        }

        guard let httpResp = response as? HTTPURLResponse else {
            throw CookieSyncError.network("桌面端响应异常")
        }

        guard (200...299).contains(httpResp.statusCode) else {
            let serverMsg = (try? JSONDecoder().decode(ServerErrorResponse.self, from: data))?.error
            throw CookieSyncError.network(
                serverMsg ?? "桌面端拒绝同步 (HTTP \(httpResp.statusCode))，请重新生成二维码"
            )
        }

        let envelope: EncryptedSyncEnvelope
        do {
            envelope = try JSONDecoder().decode(EncryptedSyncEnvelope.self, from: data)
        } catch {
            throw CookieSyncError.decryptFailed
        }

        guard let nonceData = decodeBase64Url(envelope.nonce),
              nonceData.count == 12,
              let combinedCipher = decodeBase64Url(envelope.ciphertext),
              combinedCipher.count >= 16 else {
            throw CookieSyncError.decryptFailed
        }

        let ciphertext = combinedCipher.prefix(combinedCipher.count - 16)
        let tag = combinedCipher.suffix(16)

        let plaintext: Data
        do {
            let nonce = try AES.GCM.Nonce(data: nonceData)
            let sealedBox = try AES.GCM.SealedBox(nonce: nonce, ciphertext: ciphertext, tag: tag)
            let key = SymmetricKey(data: params.keyData)
            plaintext = try AES.GCM.open(sealedBox, using: key)
        } catch {
            throw CookieSyncError.decryptFailed
        }

        do {
            return try JSONDecoder().decode(MobileCookieSyncBundle.self, from: plaintext)
        } catch {
            throw CookieSyncError.decryptFailed
        }
    }

    private static func importBundleToWebKit(_ bundle: MobileCookieSyncBundle) async throws -> CookieSyncResult {
        let cookieStore = await MainActor.run {
            WKWebsiteDataStore.default().httpCookieStore
        }

        let rfc1123 = DateFormatter()
        rfc1123.locale = Locale(identifier: "en_US_POSIX")
        rfc1123.timeZone = TimeZone(secondsFromGMT: 0)
        rfc1123.dateFormat = "EEE, dd MMM yyyy HH:mm:ss 'GMT'"

        var syncedPlatforms: [String] = []
        var syncedDisplayNames: [String] = []
        var importedCount = 0

        for site in bundle.sites {
            var siteImported = 0
            for entry in site.cookies {
                let rawDomain = entry.domain.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
                let name = entry.name.trimmingCharacters(in: .whitespacesAndNewlines)
                let value = entry.value.trimmingCharacters(in: .whitespacesAndNewlines)
                guard !rawDomain.isEmpty, !name.isEmpty, !value.isEmpty else { continue }

                let path = entry.path.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? "/" : entry.path
                let isDomainCookie = rawDomain.hasPrefix(".")
                let cleanHost = rawDomain.trimmingCharacters(in: CharacterSet(charactersIn: "."))
                let originString = isDomainCookie ? "https://www.\(cleanHost)/" : "https://\(cleanHost)/"

                guard let originUrl = URL(string: originString) else { continue }

                var headerParts = ["\(name)=\(value)", "Path=\(path)"]
                if isDomainCookie {
                    headerParts.append("Domain=\(rawDomain)")
                }
                if entry.expires > 0 {
                    let date = Date(timeIntervalSince1970: TimeInterval(entry.expires))
                    headerParts.append("Expires=\(rfc1123.string(from: date))")
                }
                if entry.secure {
                    headerParts.append("Secure")
                }
                if entry.httpOnly {
                    headerParts.append("HttpOnly")
                }
                let setCookieHeader = headerParts.joined(separator: "; ")

                var parsedCookies = HTTPCookie.cookies(
                    withResponseHeaderFields: ["Set-Cookie": setCookieHeader],
                    for: originUrl
                )
                if parsedCookies.isEmpty {
                    var props: [HTTPCookiePropertyKey: Any] = [
                        .domain: rawDomain,
                        .path: path,
                        .name: name,
                        .value: value,
                    ]
                    if entry.secure {
                        props[.secure] = "TRUE"
                    }
                    if entry.expires > 0 {
                        props[.expires] = Date(timeIntervalSince1970: TimeInterval(entry.expires))
                    }
                    if let fallback = HTTPCookie(properties: props) {
                        parsedCookies = [fallback]
                    }
                }

                for cookie in parsedCookies {
                    await cookieStore.setCookieAsync(cookie)
                    siteImported += 1
                    importedCount += 1
                }
            }

            if siteImported > 0 {
                syncedPlatforms.append(site.platform)
                syncedDisplayNames.append(site.displayName.isEmpty ? site.platform : site.displayName)
            }
        }

        guard importedCount > 0 else {
            throw CookieSyncError.emptyPayload
        }

        await IosPlatformBridge.syncCookiesToAppGroupAsync()
        return CookieSyncResult(
            platforms: syncedPlatforms,
            displayNames: syncedDisplayNames,
            cookieCount: importedCount
        )
    }

    private static func decodeBase64Url(_ encoded: String) -> Data? {
        var base64 = encoded
            .replacingOccurrences(of: "-", with: "+")
            .replacingOccurrences(of: "_", with: "/")
        let remainder = base64.count % 4
        if remainder > 0 {
            base64 += String(repeating: "=", count: 4 - remainder)
        }
        return Data(base64Encoded: base64)
    }
}

private extension WKHTTPCookieStore {
    func setCookieAsync(_ cookie: HTTPCookie) async {
        await withCheckedContinuation { continuation in
            DispatchQueue.main.async {
                self.setCookie(cookie) {
                    continuation.resume()
                }
            }
        }
    }
}
