import SwiftUI
import UIKit

@main
struct SuperDownloaderApp: App {
    @StateObject private var coordinator = DownloadCoordinator()

    init() {
        Self.configureWarmEditorialChrome()
    }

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

    private static func configureWarmEditorialChrome() {
        let navAppearance = UINavigationBarAppearance()
        navAppearance.configureWithDefaultBackground()
        navAppearance.backgroundColor = SdColors.uiBackground.withAlphaComponent(0.92)
        navAppearance.shadowColor = .clear
        navAppearance.largeTitleTextAttributes = [
            .foregroundColor: SdColors.uiForeground,
        ]
        navAppearance.titleTextAttributes = [
            .foregroundColor: SdColors.uiForeground,
        ]

        let scrollEdgeAppearance = UINavigationBarAppearance()
        scrollEdgeAppearance.configureWithTransparentBackground()
        scrollEdgeAppearance.backgroundColor = SdColors.uiBackground
        scrollEdgeAppearance.shadowColor = .clear
        scrollEdgeAppearance.largeTitleTextAttributes = [
            .foregroundColor: SdColors.uiForeground,
        ]
        scrollEdgeAppearance.titleTextAttributes = [
            .foregroundColor: SdColors.uiForeground,
        ]

        UINavigationBar.appearance().standardAppearance = navAppearance
        UINavigationBar.appearance().compactAppearance = navAppearance
        UINavigationBar.appearance().scrollEdgeAppearance = scrollEdgeAppearance
        UINavigationBar.appearance().tintColor = SdColors.uiPrimary

        let tabAppearance = UITabBarAppearance()
        tabAppearance.configureWithDefaultBackground()
        tabAppearance.backgroundColor = SdColors.uiBackground.withAlphaComponent(0.94)
        tabAppearance.shadowColor = SdColors.uiForeground.withAlphaComponent(0.08)
        UITabBar.appearance().standardAppearance = tabAppearance
        UITabBar.appearance().scrollEdgeAppearance = tabAppearance
        UITabBar.appearance().tintColor = SdColors.uiPrimary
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
