import SwiftUI
import WebKit

enum LoginSite: String, CaseIterable, Identifiable {
    case x = "https://x.com/i/flow/login"
    case xiaohongshu = "https://www.xiaohongshu.com/"
    case douyin = "https://www.douyin.com/"
    case instagram = "https://www.instagram.com/accounts/login/"
    case reddit = "https://www.reddit.com/login/"

    var id: String { rawValue }

    var displayName: String {
        switch self {
        case .x: return "X (Twitter)"
        case .xiaohongshu: return "小红书"
        case .douyin: return "抖音"
        case .instagram: return "Instagram"
        case .reddit: return "Reddit"
        }
    }
}

struct WebLoginSheet: View {
    @Environment(\.dismiss) private var dismiss
    let site: LoginSite

    var body: some View {
        NavigationStack {
            SiteWebView(url: URL(string: site.rawValue)!)
                .navigationTitle("登录 \(site.displayName)")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .confirmationAction) {
                        Button("完成") {
                            IosPlatformBridge.syncCookiesToAppGroup()
                            dismiss()
                        }
                    }
                }
        }
    }
}

private struct SiteWebView: UIViewRepresentable {
    let url: URL

    func makeUIView(context: Context) -> WKWebView {
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .default()
        let webView = WKWebView(frame: .zero, configuration: config)
        webView.load(URLRequest(url: url))
        return webView
    }

    func updateUIView(_ uiView: WKWebView, context: Context) {}
}
