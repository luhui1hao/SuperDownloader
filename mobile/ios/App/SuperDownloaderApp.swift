import SwiftUI

@main
struct SuperDownloaderApp: App {
    @StateObject private var coordinator = DownloadCoordinator()

    var body: some Scene {
        WindowGroup {
            ContentView()
                .environmentObject(coordinator)
                .tint(SdColors.primary)
                .onOpenURL { url in
                    handleDeepLink(url)
                }
        }
    }

    private func handleDeepLink(_ url: URL) {
        guard url.scheme?.lowercased() == "superdownloader" else { return }
        if url.host?.lowercased() == "cookie-sync" {
            coordinator.pendingCookieSyncUri = url.absoluteString
            return
        }
        guard let components = URLComponents(url: url, resolvingAgainstBaseURL: false),
              let target = components.queryItems?.first(where: { $0.name == "url" })?.value else {
            return
        }
        coordinator.inputUrl = target
        Task {
            await coordinator.parse(url: target)
        }
    }
}
