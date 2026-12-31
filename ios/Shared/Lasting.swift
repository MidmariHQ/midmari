import ActivityKit
import AppIntents
import Foundation

/// What the lasting notification shows. `lasting.rs` in the adapters writes it.
struct SessionPlace: ActivityAttributes {
    struct ContentState: Codable, Hashable {
        /// The round in words, and as a row of dots. Too many rounds have no dots.
        struct Round: Codable, Hashable {
            var text: String
            var now: Int
            var dots: Int
        }

        struct Step: Codable, Hashable {
            var title: String
            var text: String
            var round: Round?
            /// The word on the first button. Without one, there is nothing to press.
            var button: String
            var kind: Int
            /// The number of its bar in `bars`, and its part of that bar.
            var bar: Int
            var at: Int
            /// The seconds of the step that are over, when it stands still.
            var over: Double
            /// The step shows from here on, or from the start.
            var from: Date?
            /// The step counts down to here. Without it, the step stays.
            var to: Date?
        }

        var routine: String
        /// The rounds as bars, with the seconds and the kind of each part.
        var bars: [[[Double]]]
        var steps: [Step]
        /// Whether the first button pauses. If not, it goes on.
        var runs: Bool
        /// The words on the other buttons.
        var skip: String
        var stop: String
        /// The language of the app reads from the right. The one of the phone can be another.
        var mirrored: Bool
    }
}

/// A button. iOS wakes the app and runs this there, also while the phone is locked. "Go on" also starts the sound again.
struct Press: LiveActivityIntent, AudioPlaybackIntent {
    static let title: LocalizedStringResource = "Change the session"
    static let isDiscoverable = false
    static let authenticationPolicy = IntentAuthenticationPolicy.alwaysAllowed
    /// Only the app sets this, so the button does nothing in the process that draws it.
    @MainActor static var hear: (@MainActor @Sendable (Int32) async -> Void)?

    /// 0 pauses, 1 goes on, 2 skips, and 3 stops, as in `ios.rs`.
    @Parameter(title: "What") var what: Int
    /// From this moment on, the step waits, so the first button goes on instead.
    @Parameter(title: "Waits from") var waits: Date?

    init() {}

    init(_ what: Int, waits: Date? = nil) {
        self.what = what
        self.waits = waits
    }

    func perform() async throws -> some IntentResult {
        let waiting = waits.map { $0 <= .now } ?? false
        await Press.hear?(Int32(waiting ? 1 : what))
        return .result()
    }
}
