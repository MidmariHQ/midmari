import ActivityKit
import UIKit

/// Shows and ends the lasting notification for Rust. The calls take turns, so an old state never comes after a new one.
@MainActor enum Live {
    private static var last = Task<Void, Never> {}
    /// The list of iOS can still have one that just ended, so this is the ID of the one to change.
    private static var shown: String?
    /// False from the moment that iOS or the person takes it away.
    static var isThere: Bool { shown != nil }

    static func begin() {
        Press.hear = { what in
            midmari_press(what)
            // Rust takes the press in the next turn of the event loop, and iOS can stop the app after this.
            try? await Task.sleep(for: .milliseconds(300))
            await last.value
        }
        // The app before this one could end without a word.
        end()
        NotificationCenter.default.addObserver(
            forName: UIApplication.willTerminateNotification, object: nil, queue: nil
        ) { _ in
            // The process ends when this comes back.
            let ended = DispatchSemaphore(value: 0)
            Task.detached {
                await endAll()
                ended.signal()
            }
            _ = ended.wait(timeout: .now() + 1)
        }
    }

    static func show(_ state: SessionPlace.ContentState) {
        turn {
            let content = ActivityContent(state: state, staleDate: nil)
            if let shown, await change(shown, to: content) { return note("the lasting notification gets new steps") }
            shown = nil
            // iOS starts one only for an app on the screen. One that the person took away comes back there too.
            guard UIApplication.shared.applicationState != .background else {
                return note("the lasting notification waits until Midmari is in front")
            }
            guard ActivityAuthorizationInfo().areActivitiesEnabled else {
                return note("iOS allows no lasting notification")
            }
            do {
                let activity = try Activity.request(attributes: SessionPlace(), content: content)
                shown = activity.id
                note("the lasting notification starts")
                Task { await watch(activity) }
            } catch {
                note("iOS refused the lasting notification: \(error)")
            }
        }
    }

    static func end() {
        turn {
            shown = nil
            await endAll()
        }
    }

    /// Tells when the notification goes away and the app did not ask for it.
    private static func watch(_ activity: Activity<SessionPlace>) async {
        for await state in activity.activityStateUpdates where state == .dismissed || state == .ended {
            guard shown == activity.id else { return }
            shown = nil
            return note("the lasting notification went away: \(state)")
        }
    }

    private static func turn(_ work: @escaping @MainActor () async -> Void) {
        let before = last
        last = Task {
            await before.value
            await work()
        }
    }

    /// False when the notification is gone.
    private nonisolated static func change(_ id: String, to content: ActivityContent<SessionPlace.ContentState>) async -> Bool {
        guard let shown = Activity<SessionPlace>.activities.first(where: { $0.id == id }),
            shown.activityState == .active || shown.activityState == .stale
        else { return false }
        await shown.update(content)
        return true
    }

    private nonisolated static func endAll() async {
        for activity in Activity<SessionPlace>.activities {
            await activity.end(nil, dismissalPolicy: .immediate)
        }
    }

    private nonisolated static func note(_ text: String) {
        text.withCString { midmari_note($0) }
    }
}

/// Rust calls these on the main thread.
@c(midmari_lasting_show) public func lastingShow(_ json: UnsafePointer<CChar>) {
    let data = Data(String(cString: json).utf8)
    let reader = JSONDecoder()
    reader.dateDecodingStrategy = .secondsSince1970
    MainActor.assumeIsolated {
        do {
            Live.show(try reader.decode(SessionPlace.ContentState.self, from: data))
        } catch {
            "The lasting notification does not read: \(error)".withCString { midmari_note($0) }
        }
    }
}

@c(midmari_lasting_end) public func lastingEnd() {
    MainActor.assumeIsolated { Live.end() }
}

@c(midmari_lasting_is_there) public func lastingIsThere() -> Bool {
    MainActor.assumeIsolated { Live.isThere }
}
