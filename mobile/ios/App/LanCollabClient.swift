import Foundation

struct DesktopRemoteEndpoint: Codable, Equatable {
    let host: String
    let port: Int
    let token: String
}

enum LanCollabError: LocalizedError {
    case invalidUri
    case serverError(Int)
    case notPaired

    var errorDescription: String? {
        switch self {
        case .invalidUri: return "无效的局域网协同二维码"
        case .serverError(let code): return "桌面端返回 HTTP \(code)"
        case .notPaired: return "尚未扫码配对桌面端"
        }
    }
}

enum LanCollabClient {
    static func parseRemotePushUri(_ raw: String) -> DesktopRemoteEndpoint? {
        guard let comps = URLComponents(string: raw.trimmingCharacters(in: .whitespacesAndNewlines)),
              comps.scheme == "superdownloader",
              comps.host == "remote-push",
              let items = comps.queryItems else {
            return nil
        }
        let host = items.first(where: { $0.name == "host" })?.value ?? ""
        let port = Int(items.first(where: { $0.name == "port" })?.value ?? "") ?? 0
        let token = items.first(where: { $0.name == "token" })?.value ?? ""
        guard !host.isEmpty, port > 0, !token.isEmpty else { return nil }
        return DesktopRemoteEndpoint(host: host, port: port, token: token)
    }

    static func pushUrlToDesktop(
        endpoint: DesktopRemoteEndpoint,
        url: String,
        mode: String = "media"
    ) async throws {
        guard let target = URL(string: "http://\(endpoint.host):\(endpoint.port)/push") else {
            throw LanCollabError.invalidUri
        }
        var req = URLRequest(url: target)
        req.httpMethod = "POST"
        req.timeoutInterval = 8
        req.setValue("Bearer \(endpoint.token)", forHTTPHeaderField: "Authorization")
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try JSONSerialization.data(withJSONObject: ["url": url, "mode": mode])

        let (_, resp) = try await URLSession.shared.data(for: req)
        let code = (resp as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(code) else {
            throw LanCollabError.serverError(code)
        }
    }

    static func pullSharedFileToPhotos(rawUri: String) async throws -> String {
        let trimmed = rawUri.trimmingCharacters(in: .whitespacesAndNewlines)
        let downloadUrl: URL
        let filename: String

        if let comps = URLComponents(string: trimmed),
           comps.scheme == "superdownloader",
           comps.host == "pull-file",
           let items = comps.queryItems,
           let host = items.first(where: { $0.name == "host" })?.value,
           let port = items.first(where: { $0.name == "port" })?.value,
           let token = items.first(where: { $0.name == "token" })?.value,
           let url = URL(string: "http://\(host):\(port)/download/\(token)") {
            downloadUrl = url
            filename = items.first(where: { $0.name == "name" })?.value ?? "desktop_share.mp4"
        } else if let direct = URL(string: trimmed), ["http", "https"].contains(direct.scheme) {
            downloadUrl = direct
            filename = direct.lastPathComponent.isEmpty ? "desktop_share.mp4" : direct.lastPathComponent
        } else {
            throw LanCollabError.invalidUri
        }

        let (tempUrl, resp) = try await URLSession.shared.download(from: downloadUrl)
        let code = (resp as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(code) else {
            throw LanCollabError.serverError(code)
        }
        let ext = (filename as NSString).pathExtension.lowercased()
        let dest = FileManager.default.temporaryDirectory
            .appendingPathComponent("\(UUID().uuidString).\(ext.isEmpty ? "mp4" : ext)")
        try? FileManager.default.removeItem(at: dest)
        try FileManager.default.moveItem(at: tempUrl, to: dest)
        defer { try? FileManager.default.removeItem(at: dest) }

        if ["jpg", "jpeg", "png", "webp", "gif", "heic"].contains(ext) {
            try await PhotoLibrarySaver.saveImage(at: dest)
        } else {
            try await PhotoLibrarySaver.saveVideo(at: dest)
        }
        return filename
    }
}
