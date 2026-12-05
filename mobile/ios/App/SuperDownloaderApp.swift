import SwiftUI

@main
struct SuperDownloaderApp: App {
    @StateObject private var coordinator = DownloadCoordinator()

    var body: some Scene {
        WindowGroup {
            ContentView()
                .environmentObject(coordinator)
                .onOpenURL { url in
                    handleDeepLink(url)
                }
        }
    }

    private func handleDeepLink(_ url: URL) {
        guard url.scheme == "superdownloader",
              let components = URLComponents(url: url, resolvingAgainstBaseURL: false),
              let target = components.queryItems?.first(where: { $0.name == "url" })?.value else {
            return
        }
        Task {
            await coordinator.parse(url: target)
        }
    }
}
