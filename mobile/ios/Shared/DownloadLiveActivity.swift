import Foundation

#if canImport(ActivityKit)
import ActivityKit

@available(iOS 16.2, *)
struct DownloadActivityAttributes: ActivityAttributes {
    public struct ContentState: Codable, Hashable {
        var progress: Double
        var statusText: String
        var speedText: String
    }

    var taskId: String
    var title: String
    var platform: String
}

@MainActor
final class DownloadLiveActivityManager {
    static let shared = DownloadLiveActivityManager()
    private init() {}

    private var activities: [String: Any] = [:]

    func start(taskId: String, title: String, platform: String) {
        guard #available(iOS 16.2, *) else { return }
        guard ActivityAuthorizationInfo().areActivitiesEnabled else { return }
        let attrs = DownloadActivityAttributes(taskId: taskId, title: title, platform: platform)
        let state = DownloadActivityAttributes.ContentState(
            progress: 0.0,
            statusText: "正在下载",
            speedText: ""
        )
        if let activity = try? Activity.request(
            attributes: attrs,
            content: .init(state: state, staleDate: nil),
            pushType: nil
        ) {
            activities[taskId] = activity
        }
    }

    func update(taskId: String, progress: Double, statusText: String, speedText: String) {
        guard #available(iOS 16.2, *) else { return }
        guard let activity = activities[taskId] as? Activity<DownloadActivityAttributes> else { return }
        let state = DownloadActivityAttributes.ContentState(
            progress: min(1.0, max(0.0, progress)),
            statusText: statusText,
            speedText: speedText
        )
        Task {
            await activity.update(.init(state: state, staleDate: nil))
        }
    }

    func finish(taskId: String, finalStatus: String) {
        guard #available(iOS 16.2, *) else { return }
        guard let activity = activities.removeValue(forKey: taskId) as? Activity<DownloadActivityAttributes> else { return }
        let state = DownloadActivityAttributes.ContentState(
            progress: 1.0,
            statusText: finalStatus,
            speedText: ""
        )
        Task {
            await activity.end(.init(state: state, staleDate: nil), dismissalPolicy: .after(.now + 6))
        }
    }
}
#else
@MainActor
final class DownloadLiveActivityManager {
    static let shared = DownloadLiveActivityManager()
    private init() {}
    func start(taskId: String, title: String, platform: String) {}
    func update(taskId: String, progress: Double, statusText: String, speedText: String) {}
    func finish(taskId: String, finalStatus: String) {}
}
#endif
