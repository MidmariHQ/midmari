import ActivityKit
import SwiftUI
import WidgetKit

@main struct Notifications: WidgetBundle {
    var body: some Widget { LastingNotification() }
}

typealias Now = SessionPlace.ContentState
typealias Step = SessionPlace.ContentState.Step

struct LastingNotification: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: SessionPlace.self) { context in
            Card(state: context.state)
                .activityBackgroundTint(Look.page.opacity(Look.solid))
                .activitySystemActionForegroundColor(Look.ink)
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    Corner(state: context.state, isLeading: true)
                }
                DynamicIslandExpandedRegion(.trailing) {
                    Corner(state: context.state, isLeading: false)
                }
                DynamicIslandExpandedRegion(.bottom) {
                    Island(state: context.state)
                }
            } compactLeading: {
                Mark(state: context.state)
            } compactTrailing: {
                Each(steps: context.state.steps) { step in
                    Left(step: step).font(.callout.weight(.semibold)).multilineTextAlignment(.trailing).frame(width: 52, height: 20, alignment: .trailing)
                }
            } minimal: {
                Mark(state: context.state)
            }
            .keylineTint(Look.of(1))
        }
    }
}

/// The lock screen, with the icon and the name beside and over the session, as Android draws them around its card.
/// iOS cuts off what is higher than 160 points, so the sizes are fixed.
struct Card: View {
    let state: Now

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            Image("Icon").resizable().frame(width: 38, height: 38)
                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                .accessibilityHidden(true)
            VStack(spacing: 3) {
                HStack(spacing: 5) {
                    Text(verbatim: "Midmari").font(.system(size: 12, weight: .semibold)).foregroundStyle(Look.ink)
                    Text(verbatim: "•").font(.system(size: 12)).foregroundStyle(Look.soft).accessibilityHidden(true)
                    Routine(state: state)
                    Spacer(minLength: 0)
                }
                Words(state: state, height: 63, digits: 34, dots: true)
                if state.bars.first?.isEmpty == false {
                    Bar(state: state)
                }
                Buttons(state: state, size: 35)
            }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 9)
        .environment(\.layoutDirection, state.mirrored ? .rightToLeft : .leftToRight)
        // The light on the edge of a card, as in the app.
        .overlay {
            ContainerRelativeShape().strokeBorder(
                LinearGradient(colors: [.white.opacity(0.28), .white.opacity(0.06)], startPoint: .top, endPoint: .bottom))
        }
    }
}

/// The part of the open Dynamic Island under the camera. It is lower than the lock screen.
struct Island: View {
    let state: Now

    var body: some View {
        VStack(spacing: 5) {
            Words(state: state, height: 50, digits: 32, dots: false)
            if state.bars.first?.isEmpty == false {
                Bar(state: state)
            }
            Buttons(state: state, size: 32)
        }
        .padding(.horizontal, 4)
    }
}

/// The dark colors of `theme.slint`.
enum Look {
    static let page = Color(red: 0x2A / 255, green: 0x29 / 255, blue: 0x40 / 255)
    /// The lock screen shows through the card. With less than this, the small words are hard to read on a white one.
    static let solid = 0.8
    static let ink = Color(red: 0xFF / 255, green: 0xF6 / 255, blue: 0xE6 / 255)
    static let soft = Color(red: 0xD3 / 255, green: 0xCB / 255, blue: 0xDC / 255)
    /// The words on a bright color.
    static let dark = Color(red: 0x43 / 255, green: 0x10 / 255, blue: 0x2A / 255)

    static func of(_ kind: Int) -> Color {
        switch kind {
        case 0: Color(red: 0xD9 / 255, green: 0xA7 / 255, blue: 0xE0 / 255)
        case 1: Color(red: 0xFF / 255, green: 0x87 / 255, blue: 0x91 / 255)
        default: Color(red: 0xFF / 255, green: 0xF3 / 255, blue: 0xD5 / 255)
        }
    }
}

/// The name of the routine, as a small label.
struct Routine: View {
    let state: Now

    var body: some View {
        Text(state.routine).font(.system(size: 12, weight: .semibold)).foregroundStyle(Look.soft).lineLimit(1)
            .environment(\.layoutDirection, state.mirrored ? .rightToLeft : .leftToRight)
    }
}

/// The name of the routine beside the camera. iOS places the two sides by the language of the phone, and the app can have
/// another one.
struct Corner: View {
    let state: Now
    let isLeading: Bool
    @Environment(\.layoutDirection) private var phone

    var body: some View {
        if ((phone == .rightToLeft) == state.mirrored) == isLeading {
            Routine(state: state).padding(.horizontal, 4)
        }
    }
}

/// The countdown, with the step before it and what comes next after it.
struct Words: View {
    let state: Now
    let height: Double
    let digits: Double
    let dots: Bool

    var body: some View {
        Each(steps: state.steps) { step in
            Group {
                if step.to != nil || still(step) != nil {
                    HStack(spacing: 8) {
                        Text(whole(step.title)).font(.system(size: 17, weight: .bold)).foregroundStyle(Look.of(step.kind))
                            .lineLimit(3).minimumScaleFactor(0.6)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        VStack(spacing: 0) {
                            Group {
                                if let still = still(step) {
                                    Text(still).monospacedDigit().foregroundStyle(Look.of(step.kind))
                                } else {
                                    Left(step: step)
                                }
                            }
                            .font(.system(size: isLong(step) ? digits * 0.72 : digits, weight: .bold))
                            .multilineTextAlignment(.center)
                            if let round = step.round {
                                Text(round.text).font(.system(size: 11, weight: .medium)).foregroundStyle(Look.soft)
                                if dots, round.dots > 0 {
                                    ZStack {
                                        Rounds(of: round, isOver: false).fill(Look.ink.opacity(0.24))
                                        Rounds(of: round, isOver: true).fill(Look.of(step.kind))
                                    }
                                    .frame(height: 5).padding(.top, 3)
                                    // The words say the same.
                                    .accessibilityHidden(true)
                                }
                            }
                        }
                        .lineLimit(1).minimumScaleFactor(0.6)
                        .frame(width: 104)
                        Text(whole(step.text)).font(.system(size: 12, weight: .medium)).foregroundStyle(Look.soft)
                            .multilineTextAlignment(.trailing).lineLimit(4).minimumScaleFactor(0.75)
                            .frame(maxWidth: .infinity, alignment: .trailing)
                    }
                } else {
                    VStack(spacing: 2) {
                        Text(step.title).font(.system(size: 20, weight: .bold)).foregroundStyle(Look.of(step.kind))
                        Text(step.text).font(.system(size: 13, weight: .medium)).foregroundStyle(Look.soft)
                    }
                    .lineLimit(1).minimumScaleFactor(0.7).frame(maxWidth: .infinity)
                }
            }
            .frame(height: height)
        }
        .environment(\.layoutDirection, state.mirrored ? .rightToLeft : .leftToRight)
    }

    /// Keeps "km/h" on one line, with a sign that joins and has no width.
    private func whole(_ text: String) -> String {
        text.replacingOccurrences(of: "/", with: "\u{2060}/\u{2060}")
    }

    /// The time left in a step that stands still.
    private func still(_ step: Step) -> String? {
        let bar = state.bars[step.bar]
        guard step.from == nil, step.to == nil, step.at < bar.count else { return nil }
        // Rounded as in Rust, so the text beside it says the same.
        let left = Duration.seconds((bar[step.at][0] - step.over - 1e-6).rounded(.up))
        return left.formatted(.time(pattern: left < .seconds(3600) ? .minuteSecond : .hourMinuteSecond))
    }

    private func isLong(_ step: Step) -> Bool {
        guard let to = step.to else { return false }
        return to.timeIntervalSince(step.from ?? .now) >= 3600
    }
}

/// A dot for each round, as on the timer screen: the ones up to now, or the ones to come.
struct Rounds: Shape {
    let of: SessionPlace.ContentState.Round
    let isOver: Bool

    func path(in room: CGRect) -> Path {
        let size = min(room.height, room.width / (Double(of.dots) * 1.7))
        let start = room.midX - size * (Double(of.dots) * 1.7 - 0.7) / 2
        var path = Path()
        for at in isOver ? 0..<min(of.now, of.dots) : min(of.now, of.dots)..<of.dots {
            path.addEllipse(in: CGRect(x: start + size * 1.7 * Double(at), y: room.midY - size / 2, width: size, height: size))
        }
        return path
    }
}

/// The time that is left. iOS counts it down.
struct Left: View {
    let step: Step

    var body: some View {
        if let to = step.to {
            // It also counts while its step is still hidden. One that starts later can stand still when iOS shows it.
            Text(timerInterval: min(.now, to)...to, countsDown: true)
                .monospacedDigit().foregroundStyle(Look.of(step.kind))
        } else {
            // It keeps the line as high as with a time.
            Text(" ")
        }
    }
}

/// The sign of Midmari. It keeps one color, because each change of a color makes the drawing larger.
struct Mark: View {
    let state: Now

    var body: some View {
        Image(systemName: !state.runs && state.steps.first?.button != "" ? "pause.fill" : "hexagon.fill").foregroundStyle(Look.of(1))
    }
}

/// The round as a line of its steps, like the ring. What is over has the color of its step, and the rest is gray.
struct Bar: View {
    let state: Now

    var body: some View {
        Each(steps: state.steps) { step in
            Line(bar: state.bars[step.bar], step: step)
        }
        .frame(height: 6)
        .padding(.vertical, 3)
        .environment(\.colorScheme, .dark)
        // The time runs from left to right in every language.
        .environment(\.layoutDirection, .leftToRight)
        // The words say the same.
        .accessibilityHidden(true)
    }
}

/// The line in one step. Only the part of the step moves, because each moving bar makes the drawing larger.
struct Line: View {
    let bar: [[Double]]
    let step: Step

    var body: some View {
        GeometryReader { room in
            let width = room.size.width
            let total = max(1, bar.reduce(0) { $0 + $1[0] })
            let before = width * bar.prefix(step.at).reduce(0) { $0 + $1[0] } / total
            let part = step.at < bar.count ? width * bar[step.at][0] / total : 0
            ZStack(alignment: .leading) {
                Look.ink.opacity(0.1)
                ForEach(0..<3, id: \.self) { kind in
                    Pills(bar: bar, shows: { $0 < step.at && Int(bar[$0][1]) == kind }).fill(Look.of(kind))
                }
                if step.at < bar.count {
                    moves.tint(Look.of(step.kind)).frame(width: max(2, part)).offset(x: before)
                }
                if step.at + 1 < bar.count {
                    // The gray of the bar that moves is the one of iOS, so the steps to come have it too.
                    look(ProgressView(value: 0)).frame(width: width - before - part).offset(x: before + part)
                }
            }
            // A bar that iOS moves is higher than the line.
            .frame(width: width, height: room.size.height)
            .clipShape(Pills(bar: bar, shows: { _ in true }))
        }
    }

    @ViewBuilder private var moves: some View {
        let secs = max(1, bar[step.at][0])
        if let to = step.to {
            look(ProgressView(timerInterval: to.addingTimeInterval(-secs)...to, countsDown: false) {
                EmptyView()
            } currentValueLabel: {
                EmptyView()
            })
        } else {
            look(ProgressView(value: min(step.over, secs), total: secs))
        }
    }

    /// The bar of iOS is thinner than the line and has round ends. Cut out of a higher one, its ends are straight.
    private func look(_ bar: some View) -> some View {
        bar.progressViewStyle(.linear).scaleEffect(y: 4)
    }
}

/// Some steps of a round with round ends, and a gap to the next one. All are one shape, because each view makes the
/// drawing larger.
struct Pills: Shape {
    let bar: [[Double]]
    let shows: @Sendable (Int) -> Bool
    private var gap: Double { 3 }

    func path(in room: CGRect) -> Path {
        let total = max(1, bar.reduce(0) { $0 + $1[0] })
        var path = Path()
        var before = 0.0
        for (at, part) in bar.enumerated() {
            let width = room.width * part[0] / total
            // A short step keeps most of its length.
            let gap = at + 1 < bar.count ? min(gap, width * 0.4) : 0
            let place = CGRect(x: room.width * before / total, y: 0, width: width - gap, height: room.height)
            let round = min(place.width, place.height) / 2
            if shows(at) {
                path.addRoundedRect(in: place, cornerSize: CGSize(width: round, height: round))
            }
            before += part[0]
        }
        return path
    }
}

/// Stop, pause, and skip as icons. Their words are the names for a screen reader.
struct Buttons: View {
    let state: Now
    let size: Double

    var body: some View {
        // A step without an end waits for the person, or is the end of the session.
        let other = state.steps.first { $0.button != state.steps.first?.button }
        if let first = state.steps.first, first.button != "" {
            HStack(spacing: 20) {
                small(3, "stop.fill", state.stop)
                Button(intent: Press(state.runs ? 0 : 1, waits: other?.from)) {
                    Color.clear.frame(width: size * 1.6, height: size).contentShape(Rectangle())
                }
                .accessibilityLabel(first.button)
                .background {
                    // A bar in or over a button takes the press, so the icon that changes lies behind the clear button.
                    ZStack {
                        icon(state.runs ? "pause.fill" : "play.fill", Look.dark, on: Look.of(1))
                        if let other, let from = other.from {
                            Cover(at: from, before: .black, after: .white).blendMode(.destinationOut)
                            if other.button != "" {
                                icon("play.fill", Look.dark, on: Look.of(1))
                                    .mask { Cover(at: from, before: .black, after: .white) }
                            }
                        }
                    }
                    .compositingGroup()
                    .accessibilityHidden(true)
                }
                small(2, "forward.end.fill", state.skip)
            }
            .buttonStyle(.plain)
            .environment(\.layoutDirection, .leftToRight)
        }
    }

    private func small(_ what: Int, _ name: String, _ word: String) -> some View {
        Button(intent: Press(what)) {
            icon(name, Look.ink, on: Look.ink.opacity(0.14))
        }
        .accessibilityLabel(word)
    }

    private func icon(_ name: String, _ color: Color, on back: Color) -> some View {
        Image(systemName: name).font(.system(size: size * 0.42, weight: .bold)).foregroundStyle(color)
            .frame(width: size * 1.6, height: size)
            .background(back, in: Circle()).contentShape(Rectangle())
    }
}

/// Shows each step at its time. iOS draws a notification again only when the app asks, but it moves a bar by itself.
/// So a bar that fills in a moment uncovers a step, and another one cuts out the step before. The card is not solid, so
/// nothing can lie over the old step to hide it. iOS refuses a drawing that is too large, so a step has no more such bars.
struct Each<Content: View>: View {
    let steps: [Step]
    @ViewBuilder let content: (Step) -> Content

    var body: some View {
        ZStack {
            ForEach(Array(steps.enumerated()), id: \.offset) { _, step in
                if let from = step.from {
                    Cover(at: from, before: .black, after: .white).blendMode(.destinationOut)
                    content(step).mask { Cover(at: from, before: .black, after: .white) }
                } else {
                    content(step)
                }
            }
        }
        .compositingGroup()
    }
}

/// White shows what is under this, and black hides it.
struct Cover: View {
    let at: Date
    let before: Color
    let after: Color

    var body: some View {
        Moment(at: at, before: before, after: after)
            // The empty part of a bar is a little gray, and this makes it black or white.
            .environment(\.colorScheme, .light)
            .compositingGroup().contrast(6).luminanceToAlpha()
    }
}

/// One color before a moment, and another one from then on.
struct Moment: View {
    let at: Date
    let before: Color
    let after: Color

    var body: some View {
        GeometryReader { room in
            ProgressView(timerInterval: at.addingTimeInterval(-0.2)...at, countsDown: false) {
                EmptyView()
            } currentValueLabel: {
                EmptyView()
            }
            .progressViewStyle(.linear).tint(after)
            // The bar is thin and has round ends, so it has to be larger than the room.
            .frame(width: room.size.width).scaleEffect(x: 1.2, y: max(1, room.size.height))
            .frame(width: room.size.width, height: room.size.height)
        }
        .background(before).clipped()
    }
}
