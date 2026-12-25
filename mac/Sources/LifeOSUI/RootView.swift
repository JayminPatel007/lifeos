import LifeOSDomain
import SwiftUI

public struct RootView: View {
    /// The size the window opens at. Its minimum is `Zoom.leastRoom`.
    public static let windowSize = CGSize(width: 1200, height: 780)
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Bindable var store: AppStore

    public init(store: AppStore) {
        Fonts.register()
        self.store = store
    }

    public var body: some View {
        let theme = store.theme
        ZStack(alignment: .topLeading) {
            VStack(spacing: 0) {
                if !store.isZen { NavigationBar(store: store) }
                if hasStrip, !store.isZen { TimeStrip(store: store) }
                if store.isUnreachable { MessageBar(kind: .offline) }
                if let conflict = store.conflict, store.dialog == nil {
                    MessageBar(kind: .changed(conflict) { Task { await store.reload() } })
                }
                screen
            }
            .accessibilityHidden(store.dialog != nil)
            .covered(store.isScreenCovered)
            overlays
        }
        // A change can put other text in the field with the keyboard, which AppKit takes for typing.
        // It gets there after this update.
        .onChange(of: store.stepNumber) { Task { store.forgetTyping() } }
        .type(13.5).foregroundStyle(theme.text)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(theme.bg)
        .coordinateSpace(.named(windowSpace))
        .environment(\.theme, theme)
        .environment(\.colorScheme, theme.isDark ? .dark : .light)
    }

    private var hasStrip: Bool {
        switch store.place {
        case .day, .week, .year, .aspiration: true
        // Without a DuoCycle, the screen itself says what one is.
        case .duoCycle: store.life.map { $0.duoCycle ?? $0.nextDuoCycle != nil } ?? true
        default: false
        }
    }

    @ViewBuilder private var screen: some View {
        switch store.place {
        case .day: DayScreen(store: store)
        case .week(let monday): WeekScreen(store: store, monday: monday)
        case .duoCycle: DuoCycleScreen(store: store)
        case .year(let year): YearScreen(store: store, year: year)
        case .annualReview(let year): AnnualReviewScreen(store: store, year: year)
        case .trackers: TrackersScreen(store: store)
        case .overview: OverviewScreen(store: store)
        case .aspiration(let id): AspirationScreen(store: store, id: id)
        case .principles(let isFromDay): PrinciplesScreen(store: store, isFromDay: isFromDay)
        case .topics, .topic, .neuroBits, .people, .remembrance: KnowledgeScreen(store: store)
        }
    }

    @ViewBuilder private var overlays: some View {
        if store.isEndOfDayOpen, let snapshot = store.snapshot {
            Color.clear.contentShape(.rect).onTapGesture { store.isEndOfDayOpen = false }.accessibilityHidden(true)
            EndOfDayPanel(store: store, snapshot: snapshot)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
                .padding(.trailing, 24).padding(.bottom, 70).padding(.top, 8)
                .covered(store.dialog != nil || !store.panels.isEmpty || store.palette != nil)
        }
        ZStack(alignment: .trailing) {
            if store.isReviewOpen, let week = store.reviewed {
                ReviewDrawer(store: store, week: week).transition(.move(edge: .trailing))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .trailing).padding(.top, store.isZen ? 0 : 48).clipped()
        .animation(reduceMotion ? nil : .easeOut(duration: 0.16), value: store.isReviewOpen)
        .covered(store.dialog != nil || !store.panels.isEmpty || store.palette != nil)
        ZStack {
            if let dialog = store.dialog { DialogLayer(store: store, dialog: dialog).id(store.dialogNumber) }
        }
        .animation(reduceMotion ? nil : .easeOut(duration: 0.12), value: store.dialog != nil)
        .covered(!store.panels.isEmpty)
        PanelLayer(store: store)
        if store.palette != nil { CommandPalette(store: store) }
        // The palette is in the same place, and what is typed there comes first.
        if let state = store.backupState, store.palette == nil { BackupStateBar(state: state) } else if let hint = store.hint { ShortcutHintBar(hint: hint) }
    }
}

private struct NavigationBar: View {
    @Environment(\.theme) private var theme
    let store: AppStore

    private enum View4: String, CaseIterable { case day = "Day", week = "Week", duoCycle = "DuoCycle", year = "Year" }
    private var chosen: View4? {
        switch store.place {
        case .day: .day
        case .week: .week
        case .duoCycle: .duoCycle
        case .year: .year
        default: nil
        }
    }

    var body: some View {
        HStack(spacing: 24) {
            Text("LifeOS").type(15, 700).padding(.trailing, 6)
            ForEach(AppStore.Zone.allCases, id: \.self) { zone in
                let isOn = zone == store.place.zone
                Hovering { hovering in
                    PlainButton {
                        store.open(zone)
                        store.didByHand(zone.command)
                    } label: {
                        Text(zone.rawValue).type(14, isOn ? 650 : 500)
                            .foregroundStyle(isOn || hovering ? theme.text : theme.text2).frame(height: 48)
                    }
                    .accessibilityAddTraits(isOn ? .isSelected : [])
                }
            }
            Spacer(minLength: 0)
            SegmentedControl(segments: View4.allCases.map { ($0, $0.rawValue) }, chosen: chosen, size: .large) {
                switch $0 {
                case .day: store.go(.day(store.today))
                case .week: store.openWeek()
                case .duoCycle: store.go(.duoCycle)
                case .year: store.go(.year(store.today.year))
                }
            }
        }
        .padding(.horizontal, 24).frame(height: 48)
    }
}

/// The bar above the content when something is wrong.
struct MessageBar: View {
    enum Kind { case offline, changed(String, reload: () -> Void) }
    @Environment(\.theme) private var theme
    let kind: Kind
    var body: some View {
        HStack(spacing: 9) {
            switch kind {
            case .offline:
                Icon(glyph: .warning, size: 16)
                Text("Server unreachable.").type(13.5, 650)
                Text("You are looking at the last loaded data. Changes cannot be saved until it is back.")
                Spacer()
                Text("Trying again every second")
            case .changed(let message, let reload):
                Icon(glyph: .info, size: 16)
                Text(message)
                Spacer()
                TextButton(title: "Reload", action: reload)
            }
        }
        .type(13.5).padding(.horizontal, 24).frame(height: 38)
        .background(isOffline ? theme.offline : theme.raised)
    }
    private var isOffline: Bool { if case .offline = kind { true } else { false } }
}

/// A screen without its data: loading, or why it failed.
struct Unloaded<Skeleton: View>: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let what: String
    @ViewBuilder let skeleton: Skeleton
    var body: some View {
        if let reason = store.loadFailure {
            EmptyScreen(title: "Could not load \(what)", text: reason) {
                TextButton(title: "Try again", size: .page, isPrimary: true) { Task { await store.load() } }
            }
        } else {
            // A quick load shows nothing in between.
            Local(false) { isSlow in
                skeleton.opacity(isSlow.wrappedValue ? 1 : 0).accessibilityHidden(true)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .task {
                        try? await Task.sleep(for: .milliseconds(150))
                        if !Task.isCancelled { isSlow.wrappedValue = true }
                    }
            }
        }
    }
}

/// Blocks in place of the content.
struct BlockSkeleton: View {
    @Environment(\.theme) private var theme
    var body: some View {
        VStack(spacing: 12) {
            ForEach(0..<6, id: \.self) { _ in RoundedRectangle(cornerRadius: 8).fill(theme.panel).frame(height: 60) }
        }
        .padding(24).frame(maxHeight: .infinity, alignment: .top)
    }
}

struct EmptyScreen<Buttons: View>: View {
    @Environment(\.theme) private var theme
    let title, text: String
    @ViewBuilder let button: Buttons
    var body: some View {
        VStack(spacing: 10) {
            Text(title).type(22, 650)
            Text(text).type(15).foregroundStyle(theme.text2).multilineTextAlignment(.center)
            button.padding(.top, 6)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .overlay(alignment: .top) { theme.line.frame(height: 1) }
    }
}

/// The fixed bar at the bottom of a screen.
struct FooterBar: ViewModifier {
    @Environment(\.theme) private var theme
    let height: CGFloat
    func body(content: Content) -> some View {
        content.padding(.horizontal, 24).frame(maxWidth: .infinity, alignment: .leading).frame(height: height - 1)
            .background(theme.panel).padding(.top, 1).background(theme.line)
    }
}

/// A page's header: 54 high under a rule.
struct HeaderBar: ViewModifier {
    @Environment(\.theme) private var theme
    var height: CGFloat = 54
    func body(content: Content) -> some View {
        content.padding(.horizontal, 24).frame(maxWidth: .infinity, alignment: .leading).frame(height: height - 1)
            .padding(.top, 1).overlay(alignment: .top) { theme.line.frame(height: 1) }
    }
}

/// How much time is left, on every screen about time.
struct TimeStrip: View {
    @Environment(\.theme) private var theme
    let store: AppStore

    var body: some View {
        content
            .padding(EdgeInsets(top: 4, leading: 24, bottom: 10, trailing: 24))
            .frame(maxWidth: .infinity, alignment: .leading).frame(height: 70)
    }

    @ViewBuilder private var content: some View {
        if let year, let figure = figure(of: year) {
            countdown(figure) { months(year) }
        } else if let cycle {
            countdown(figure(of: cycle)) {
                HStack(spacing: 0) { ForEach(cycle.weekStarts, id: \.self) { week($0) } }
            }
        } else if store.life != nil {
            HStack(spacing: 16) {
                Text("A DuoCycle is eight weeks toward one to three priorities. Start one, and the days left show here.")
                    .type(15).foregroundStyle(theme.text2)
                Spacer(minLength: 0)
                TextButton(title: "New DuoCycle", size: .page) { store.dialog = .duoCycle(editing: nil) }
                    .disabled(store.isUnreachable)
            }
        }
    }

    private func countdown(_ figure: Figure, @ViewBuilder calendar: () -> some View) -> some View {
        HStack(spacing: 0) {
            HStack(spacing: 11) {
                Text(String(figure.number)).type(46, 700).kerning(-1.5).frame(height: 46).fixedSize()
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(figure.words, id: \.self) { Text($0).frame(height: 16) }
                }
                .foregroundStyle(theme.text2).fixedSize()
            }
            .accessibilityElement(children: .combine)
            .frame(width: 230, alignment: .leading)
            calendar()
        }
    }

    private var year: Int? { if case .year(let year) = store.place { year } else { nil } }
    private var cycle: DuoCycle? { store.life?.duoCycle ?? store.life?.nextDuoCycle }

    private typealias Figure = (number: Int, words: [String])

    private func figure(of year: Int) -> Figure? {
        guard let first = Day(year: year, month: 1, day: 1), let last = Day(year: year, month: 12, day: 31) else { return nil }
        if last < store.today { return (year, ["is over"]) }
        return first > store.today
            ? (store.today.days(until: first), ["days until", "\(year) starts"])
            : (store.today.days(until: last), ["days left", "in \(year)"])
    }

    private func figure(of cycle: DuoCycle) -> Figure {
        cycle.start > store.today
            ? (store.today.days(until: cycle.start), ["days until", "your DuoCycle starts"])
            : (cycle.daysLeft(after: store.today), ["days left", "in this DuoCycle"])
    }

    private func months(_ year: Int) -> some View {
        GeometryReader { space in
            let first = Day(year: year, month: 1, day: 1)!
            let days = CGFloat(first.days(until: Day(year: year, month: 12, day: 31)!) + 1)
            HStack(spacing: 0) {
                ForEach(1...12, id: \.self) { month in
                    let start = Day(year: year, month: month, day: 1)!
                    let length = start.days(until: start.firstOfNextMonth)
                    let passed = CGFloat(min(max(start.days(until: store.today), 0), length)) / CGFloat(length)
                    VStack(alignment: .leading, spacing: 7) {
                        GeometryReader { bar in
                            HStack(spacing: 0) {
                                theme.gone.frame(width: bar.size.width * passed)
                                theme.text2
                            }.clipShape(.rect(cornerRadius: 2))
                        }.frame(height: 20)
                        Text(start.monthName.prefix(3)).type(12).foregroundStyle(theme.text3).frame(height: 16)
                    }
                    .padding(.trailing, 3).frame(width: space.size.width * CGFloat(length) / days, alignment: .leading)
                }
            }
        }
        .frame(height: 43)
    }

    private func week(_ start: Day) -> some View {
        let isCurrent = start == store.today.monday
        return VStack(alignment: .leading, spacing: 7) {
            HStack(spacing: 2) {
                ForEach(0..<7, id: \.self) { offset in
                    let day = start.adding(offset)
                    cell(day).zIndex(day == store.today ? 1 : 0)
                }
            }
            Text(isCurrent ? "This week" : start.short)
                .type(12, isCurrent ? 650 : 400).foregroundStyle(isCurrent ? theme.text : theme.text3)
                .fixedSize().frame(height: 16)
        }
        .padding(.trailing, 6).frame(maxWidth: .infinity, alignment: .leading)
    }

    private func cell(_ day: Day) -> some View {
        let isToday = day == store.today
        return PlainButton("Open \(day.long(today: store.today))") { store.open(day) } label: {
            RoundedRectangle(cornerRadius: isToday ? 3 : 2)
                .fill(isToday ? theme.text : day < store.today ? theme.gone : theme.text2)
                .background {
                    if isToday {
                        RoundedRectangle(cornerRadius: 7).fill(theme.text).padding(-4)
                        RoundedRectangle(cornerRadius: 5).fill(theme.bg).padding(-2)
                    }
                }
                .overlay {
                    if store.place == .day(day), !isToday {
                        RoundedRectangle(cornerRadius: 5).strokeBorder(theme.text, lineWidth: 2).padding(-3)
                    }
                }
                .frame(height: 20)
        }
    }
}
