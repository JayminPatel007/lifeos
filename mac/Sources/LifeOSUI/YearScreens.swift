import LifeOSDomain
import SwiftUI

/// Year: where does each Life Aspiration land? `docs/design.md` section 9.4.
struct YearScreen: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let year: Int
    private static let goalRow: CGFloat = 44
    private static let check: CGFloat = 18
    private static let dates: CGFloat = 44

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                IconButton(name: "Show \(year - 1)", glyph: .left, size: 26) { store.go(.year(year - 1)) }
                Text(String(year)).type(18, 650)
                IconButton(name: "Show \(year + 1)", glyph: .right, size: 26) { store.go(.year(year + 1)) }
                Spacer()
                if let focus = store.year?.focus, !focus.isEmpty {
                    let line = focus.split(whereSeparator: \.isNewline).joined(separator: " ")
                    PlainButton("Focus for \(year): \(line)") { store.go(.annualReview(year - 1)) } label: {
                        HStack(spacing: 8) {
                            Text("Focus for \(String(year))").type(13.5, 650).fixedSize()
                            Text(line).foregroundStyle(theme.text2).lineLimit(1).truncationMode(.tail)
                        }
                    }
                    .padding(.leading, 40).help(focus)
                } else if store.canSetFocus(for: year) {
                    SetFocusButton(store: store, year: year)
                } else {
                    Text("Where each Life Aspiration lands").foregroundStyle(theme.text2)
                }
            }
            .modifier(HeaderBar(height: 46))
            if let snapshot = store.year {
                ScrollingContent { width in
                    calendar(snapshot, YearPlan(snapshot.life, year: year), width)
                }
                .showsNotice(of: store)
                footer(snapshot)
            } else {
                Unloaded(store: store, what: String(year)) { BlockSkeleton() }
            }
        }
    }

    private func calendar(_ snapshot: YearSnapshot, _ plan: YearPlan, _ width: CGFloat) -> some View {
        let first = Day(year: year, month: 1, day: 1)!, last = Day(year: year, month: 12, day: 31)!
        let days = CGFloat(first.days(until: last) + 1), calendar = width - Chart.gutter
        let x = { (day: Day) in Chart.gutter + min(max(CGFloat(first.days(until: day)) / days, 0), 1) * calendar }
        let today = store.today.year == year ? x(store.today) : nil
        let datesTop: CGFloat = 60
        var tops: [CGFloat] = [], y = datesTop + (plan.fixedDates.isEmpty ? 0 : Self.dates)
        let heights = plan.rows.map { max(CGFloat($0.marks.count) * Self.goalRow + 12, 62) }
        for height in heights { tops.append(y); y += height }
        let height = y
        return ZStack(alignment: .topLeading) {
            Canvas { context, _ in
                if let current = plan.slots.first(where: { $0.kind == .current }) {
                    let left = x(current.start), right = x(current.start.adding(56))
                    context.fill(
                        Path(CGRect(x: left, y: 0, width: right - left, height: height)), with: .color(theme.panel))
                }
                for (row, top) in zip(plan.rows, tops) {
                    context.rule(y: top, width: width, theme.line)
                    for (index, mark) in row.marks.enumerated() {
                        draw(mark, row.hue, top + 6 + CGFloat(index) * Self.goalRow, x, in: context)
                    }
                }
                if !plan.fixedDates.isEmpty { context.rule(y: datesTop, width: width, theme.line) }
                if let today { context.today(x: today, height: height, theme.text) }
                for ((row, top), height) in zip(zip(plan.rows, tops), heights) where row.marks.isEmpty && year >= store.today.year {
                    context.line(today ?? Chart.gutter, width, y: top + height / 2, theme.hue(row.hue), dotted: true)
                }
            }
            .accessibilityHidden(true)
            GutterLabel(
                hue: nil, title: "DuoCycles",
                status: year < store.today.year
                    ? "\(plan.slots.count) in \(year)"
                    : plan.freeSlots == 0 ? "No more fit this year" : "\(plan.freeSlots) more fit\(plan.freeSlots == 1 ? "s" : "") this year",
                height: 52
            ).offset(y: 4)
            ForEach(plan.slots, id: \.start) { slot in
                slotButton(slot, snapshot.life).at(x(slot.start) + 1, 12, min(56 / days * calendar, width - x(slot.start)) - 3, 36, .center)
            }
            if !plan.fixedDates.isEmpty { fixedDates(plan.fixedDates, x, width).offset(y: datesTop) }
            ForEach(plan.rows.indices, id: \.self) { index in
                let row = plan.rows[index], top = tops[index]
                PlainButton("\(row.aspiration.title), \(row.status)") { store.go(.aspiration(row.id)) } label: {
                    GutterLabel(
                        hue: row.hue, title: row.aspiration.title, status: row.status, needsAttention: row.needsAttention,
                        height: heights[index] - 8)
                }.offset(y: top + 4)
                if row.marks.isEmpty, row.needsAttention, year == store.today.year {
                    GoalStarter(store: store, alignment: snapshot.life.alignment, aspiration: row.aspiration)
                    .patch(theme.bg).at(min(x(store.today) + 90, width - 100), top + heights[index] / 2 - 12)
                }
                ForEach(Array(row.marks.enumerated()), id: \.element.id) { order, mark in
                    label(mark, row, snapshot.life, x, width)
                        .offset(y: top + 6 + CGFloat(order) * Self.goalRow)
                }
            }
        }
        .frame(width: width, height: height + 6, alignment: .topLeading)
    }

    /// One line, however many there are, so that the Life Aspirations keep their place.
    private func fixedDates(_ dates: [YearPlan.FixedDate], _ x: (Day) -> CGFloat, _ width: CGFloat) -> some View {
        let start = store.today.year == year ? x(store.today) + 12 : Chart.gutter
        func title(_ range: Range<Int>) -> String { dates[range.lowerBound].action.title.text }
        func rest(_ range: Range<Int>) -> String {
            (range.count > 1 ? "+\(range.count - 1), " : "") + dates[range.lowerBound].when
        }
        /// With little room, the title says more than the day, which the place of the mark tells roughly.
        func rest(_ range: Range<Int>, within room: CGFloat) -> String {
            let all = rest(range)
            return room >= min(length(range), Fonts.width(all, 12.5) + 76) ? all : range.count > 1 ? "+\(range.count - 1)" : ""
        }
        func length(_ range: Range<Int>) -> CGFloat { Fonts.width(title(range), 12.5) + 6 + Fonts.width(rest(range), 12.5) }
        let places = YearDatePlaces(marks: dates.map { x($0.day) }, in: start...width, length: length).places
        return ZStack(alignment: .topLeading) {
            GutterLabel(hue: nil, title: "Fixed dates", status: "\(dates.count) to come", height: Self.dates - 8).offset(y: 4)
            ForEach(places, id: \.dates) { place in
                let first = dates[place.dates.lowerBound], label = place.label ?? (place.x + 8, 0)
                let left = min(place.x - 8, label.x), right = max(place.x + 8, label.x + label.room)
                let all = dates[place.dates].map { "\($0.action.title.text), \($0.when)" }
                MenuButton(name: all.joined(separator: "; ")) { button in
                    if all.count == 1 { return open(first) }
                    store.show(.choices(dates[place.dates].map { date in
                        Choice(title: date.action.title.text, note: date.when) { open(date) }
                    }), under: button)
                } label: {
                    ZStack(alignment: .topLeading) {
                        Canvas { context, _ in context.planned(x: 8, y: 8, theme.hue(first.hue), on: theme.bg) }
                            .frame(width: 16, height: 16).offset(x: place.x - 8 - left, y: 14)
                        if label.room > 0 {
                            HStack(spacing: 6) {
                                Text(title(place.dates)).foregroundStyle(theme.text)
                                Text(rest(place.dates, within: label.room)).foregroundStyle(theme.text2).fixedSize()
                            }
                            .type(12.5).lineLimit(1).truncationMode(.tail)
                            .frame(width: label.room, height: Self.dates, alignment: .leading).offset(x: label.x - left)
                        }
                    }
                    .frame(width: right - left, height: Self.dates, alignment: .topLeading).contentShape(.rect)
                }
                .help(all.joined(separator: "\n")).offset(x: left)
            }
        }
    }
    private func open(_ date: YearPlan.FixedDate) {
        store.open(.init(id: date.action.id, doDate: date.action.doDate, waitingSince: date.action.waitingSince))
    }

    private func draw(_ mark: YearPlan.Mark, _ hue: Hue, _ y: CGFloat, _ x: (Day) -> CGFloat, in context: GraphicsContext) {
        let span = Self.span(of: mark.shape, x)
        var ribbon: Path {
            let corners = RectangleCornerRadii(bottomTrailing: 7, topTrailing: 7)
            let rect = CGRect(x: span.lowerBound, y: y + 5, width: span.upperBound - span.lowerBound, height: 34)
            return UnevenRoundedRectangle(cornerRadii: corners).path(in: rect)
        }
        switch mark.shape {
        case .ribbon: context.fill(ribbon, with: .color(theme.hue(hue)))
        case .outline:
            context.stroke(ribbon, with: .color(theme.hue(hue)), style: StrokeStyle(lineWidth: 1.5, dash: [4.5, 3]))
        case .late(let day): context.tick(x(day), y + 8, y + 36, theme.attention, width: 3)
        case .check: break
        }
    }

    /// From the left edge of a mark to its right edge.
    private static func span(of shape: YearPlan.Mark.Shape, _ x: (Day) -> CGFloat) -> ClosedRange<CGFloat> {
        switch shape {
        case .ribbon(let from, let to), .outline(let from, let to): x(from)...max(x(from) + 4, x(to))
        case .check(let day): x(day) - check / 2...x(day) + check / 2
        case .late(let day): x(day)...x(day)
        }
    }

    @ViewBuilder private func label(
        _ mark: YearPlan.Mark, _ row: YearPlan.Row, _ life: LifeData, _ x: (Day) -> CGFloat, _ width: CGFloat
    ) -> some View {
        let isNotable = life.notable(.goal(mark.goal.id)) != nil
        let status = Fonts.width(mark.label, 12.5)
        let length = Fonts.width(mark.goal.title, 13.5, 650) + 10 + status + (isNotable ? 24 : 0)
        let isRibbon =
            switch mark.shape {
            case .ribbon, .outline: true
            case .check, .late: false
            }
        let place = YearLabelPlace(
            length: length, mark: Self.span(of: mark.shape, x), isRibbon: isRibbon,
            today: store.today.year == year ? x(store.today) : nil, calendar: Chart.gutter...width)
        let isOnHue = if case .ribbon = mark.shape { place.isInside } else { false }
        let isLate = if case .late = mark.shape { true } else { false }
        if case .check(let day) = mark.shape {
            Icon(glyph: .check, size: 11).foregroundStyle(theme.onHue).frame(width: Self.check, height: Self.check)
                .background(theme.hue(row.hue), in: .circle).offset(x: x(day) - Self.check / 2, y: 13)
        }
        PlainButton("\(mark.goal.title), \(mark.label)") { store.open(mark.goal) } label: {
            HStack(spacing: 10) {
                Text(mark.goal.title).type(13.5, 650).layoutPriority(1)
                if isNotable { Icon(glyph: .spark, size: 14, filled: true).foregroundStyle(theme.notable) }
                Text(mark.label).type(12.5).frame(minWidth: min(status, 80), alignment: .leading)
                    .foregroundStyle(isOnHue ? theme.onHue : isLate ? theme.attention : theme.text2)
            }
            .foregroundStyle(isOnHue ? theme.onHue : theme.text).lineLimit(1).truncationMode(.tail)
            .frame(maxWidth: place.room, alignment: .leading).fixedSize(horizontal: true, vertical: false)
            .frame(height: Self.goalRow)
        }
        .help("\(mark.goal.title), \(mark.label)")
        .offset(x: place.x)
    }

    /// A DuoCycle that is planned opens its form, one that is over what became of it, the current one its screen, and
    /// an empty place the form of a new one.
    @ViewBuilder private func slotButton(_ slot: YearPlan.Slot, _ life: LifeData) -> some View {
        if let planned = life.plannedDuoCycles.first(where: { $0.start == slot.start }) {
            PlainButton("Edit the DuoCycle from \(slot.start.short)") { store.dialog = .duoCycle(editing: planned) } label: {
                slotView(slot)
            }
            .help(planned.priorities.map(\.title).joined(separator: "\n")).disabled(store.isUnreachable)
        } else if slot.kind == .free {
            Hovering { isOver in
                PlainButton("Plan a DuoCycle from \(slot.start.short)") {
                    store.dialog = .duoCycle(editing: nil, start: slot.start)
                } label: {
                    slotView(slot, isOver: isOver)
                }
            }
            .help("Plan a DuoCycle from \(slot.start.short)").disabled(store.isUnreachable)
        } else if let past = life.pastDuoCycles.first(where: { $0.start == slot.start }) {
            MenuButton(name: "DuoCycle from \(slot.start.short), \(past.score)") {
                store.show(.pastDuoCycle(past.id), under: $0)
            } label: {
                slotView(slot)
            }
            .help(past.priorities.map(\.title).joined(separator: "\n"))
        } else {
            PlainButton("Open this DuoCycle, from \(slot.start.short)") { store.go(.duoCycle) } label: { slotView(slot) }
        }
    }

    private func slotView(_ slot: YearPlan.Slot, isOver: Bool = false) -> some View {
        let shape = RoundedRectangle(cornerRadius: 7)
        let text =
            switch slot.kind {
            case .current: "This one"
            case .past(let achieved, let total): "\(achieved) of \(total)"
            case .free, .planned: slot.start.short
            }
        return Text(text).type(slot.kind == .current ? 13.5 : 12.5, slot.kind == .current ? 650 : 400).lineLimit(1)
            .foregroundStyle(slot.kind == .current ? theme.onAccent : isOver ? theme.text : theme.text2)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background {
                switch slot.kind {
                case .current: shape.fill(theme.accent)
                case .past, .planned: shape.fill(theme.raised)
                case .free: shape.strokeBorder(isOver ? theme.text : theme.text3, style: StrokeStyle(lineWidth: 1.5, dash: [4.5, 3]))
                        .contentShape(.rect)
                }
            }
            .accessibilityElement().accessibilityLabel("DuoCycle from \(slot.start.short), \(text)")
    }

    private func footer(_ year: YearSnapshot) -> some View {
        // In a narrow window, the words that say what a review is made of go first.
        ViewThatFits(in: .horizontal) {
            footer(year, isNarrow: false)
            footer(year, isNarrow: true)
        }
        .modifier(FooterBar(height: 86))
    }

    private func footer(_ year: YearSnapshot, isNarrow: Bool) -> some View {
        let done = year.goalsCompleted.compactMap(year.life.alignment.goal)
        return HStack(spacing: isNarrow ? 16 : 36) {
            fact("\(done.count)", done.count == 1 ? "Goal completed" : "Goals completed", done.first?.title ?? "none yet")
            if !year.priorities.isEmpty {
                fact(
                    "\(year.priorities.count(where: \.isAchieved)) of \(year.priorities.count)", "priorities achieved",
                    "in \(year.begunCycles.count) DuoCycle\(year.begunCycles.count == 1 ? "" : "s")")
            }
            if let reviews = year.reviews { fact(reviews.count, "weekly reviews", reviews.since ?? "complete") }
            PlainButton("\(year.notables.count) Notables, see Remembrance") { store.go(.remembrance(self.year)) } label: {
                fact("\(year.notables.count)", year.notables.count == 1 ? "Notable" : "Notables", "see Remembrance")
            }
            Spacer(minLength: 0)
            HStack(spacing: 16) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Annual review").type(13.5, 650)
                    if !isNarrow { Text("Highlights, Lessons, Next year’s focus").type(12.5).foregroundStyle(theme.text2) }
                }.fixedSize()
                TextButton(title: "Open", name: "Open annual review") { store.go(.annualReview(self.year)) }
            }
        }
    }

    private func fact(_ figure: String, _ what: String, _ more: String) -> some View {
        HStack(spacing: 10) {
            Text(figure).type(26, 700).kerning(-0.5).fixedSize()
            VStack(alignment: .leading, spacing: 0) {
                Text(what).frame(height: 16)
                Text(more).foregroundStyle(theme.text3).lineLimit(1).truncationMode(.tail)
                    .frame(maxWidth: 170, alignment: .leading).fixedSize(horizontal: true, vertical: false).frame(height: 16)
            }
        }
        .accessibilityElement(children: .combine)
    }
}

// MARK: Annual review

/// Leads to where the focus of `year` is written, which is the review of the year before.
private struct SetFocusButton: View {
    let store: AppStore
    let year: Int
    var body: some View { TextButton(title: "Set a focus for \(year)") { store.setFocus(for: year) }.disabled(store.isUnreachable) }
}

/// A page with a wide column and a side panel of 366.
struct TwoColumns<Main: View, Side: View>: View {
    @Environment(\.theme) private var theme
    /// Off where the bar above already has one.
    var hasRule = true
    @ViewBuilder let main: Main
    @ViewBuilder let side: Side
    var body: some View {
        HStack(spacing: 0) {
            main.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            ScrollView { side.padding(.horizontal, 22).padding(.vertical, 18).frame(width: 365, alignment: .leading) }
                .scrollIndicators(.never).frame(width: 365).background(theme.panel)
                .padding(.leading, 1).background(theme.line)
        }
        .overlay(alignment: .top) { if hasRule { theme.line.frame(height: 1) } }
    }
}

struct AnnualReviewScreen: View {
    @Environment(\.theme) private var theme
    @Bindable var store: AppStore
    let year: Int
    private static let focus = "focus"

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                IconButton(name: "Back to Year", glyph: .left) { store.go(.year(year)) }
                Text("Annual review").type(20, 650)
                IconButton(name: "Show \(year - 1)", glyph: .left) { store.go(.annualReview(year - 1)) }.padding(.leading, 20)
                Text(String(year)).type(16, 650)
                IconButton(name: "Show \(year + 1)", glyph: .right) { store.go(.annualReview(year + 1)) }
                if let failure = store.failure { ErrorLine(failure.message) }
                Spacer()
                SaveStatus(text: store.textStatus).padding(.trailing, 10)
                if let review = store.year?.review {
                    Text(review.isComplete ? "Complete" : "Not complete").type(13.5, review.isComplete ? 600 : 400)
                        .foregroundStyle(review.isComplete ? theme.done : theme.text2).padding(.trailing, 10)
                    TextButton(
                        title: review.isComplete ? "Reopen" : "Complete", size: .page, isPrimary: !review.isComplete,
                        name: review.isComplete ? "Reopen annual review" : "Complete annual review"
                    ) {
                        Task { await store.changeAnnual { review.isComplete ? $0.reopen() : $0.complete() } }
                    }.disabled(store.isUnreachable)
                }
            }
            .modifier(HeaderBar())
            if let snapshot = store.year {
                TwoColumns {
                    // Someone who came to write the focus starts there.
                    let isFocusAsked = store.keyRequest == .nextFocus
                    ScrollViewReader { reader in
                        ScrollView {
                            VStack(alignment: .leading, spacing: 20) {
                                if !snapshot.focus.isEmpty || store.canSetFocus(for: year) {
                                    VStack(alignment: .leading, spacing: 8) {
                                        Text("Focus for \(String(year))").type(14, 650)
                                        if snapshot.focus.isEmpty { SetFocusButton(store: store, year: year) } else {
                                            Text(snapshot.focus).lineSpacing(3).textSelection(.enabled)
                                                .fixedSize(horizontal: false, vertical: true)
                                        }
                                    }
                                }
                                text("Highlights", "What went well this year?", $store.annual.highlights, snapshot)
                                text("Lessons", "What did this year teach you?", $store.annual.lessons, snapshot)
                                text(
                                    "Next year’s focus", "What matters most next year?", $store.annual.nextFocus, snapshot,
                                    startsFocused: isFocusAsked
                                ).id(Self.focus)
                            }.padding(.horizontal, 24).padding(.vertical, 18)
                        }
                        .scrollIndicators(.never).task { if isFocusAsked { reader.scrollTo(Self.focus) } }
                    }
                } side: {
                    side(snapshot)
                }
            } else {
                Unloaded(store: store, what: "the annual review") { BlockSkeleton() }
            }
        }
    }

    private func text(
        _ title: String, _ prompt: String, _ text: Binding<String>, _ year: YearSnapshot, startsFocused: Bool = false
    ) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).type(14, 650)
            if startsFocused, year.review.isComplete {
                Text("The review of \(String(self.year)) is complete. Reopen it to write this.").foregroundStyle(theme.attention)
            }
            TextArea(
                name: title, text: text, prompt: prompt, lines: 6, isReadOnly: year.review.isComplete || store.isCompleting,
                startsFocused: startsFocused, leave: store.saveOpenText)
            if text.wrappedValue.count > AnnualReview.maxCharacters {
                ErrorLine("\(text.wrappedValue.count) of \(AnnualReview.maxCharacters) characters")
            }
        }
    }

    private func side(_ year: YearSnapshot) -> some View {
        VStack(alignment: .leading, spacing: 7) {
            HStack(spacing: 0) {
                total("\(year.actionsCompleted)", "Actions completed")
                if let reviews = year.reviews {
                    total(reviews.count, ["weekly reviews", reviews.since].compactMap { $0 }.joined(separator: ", "))
                }
            }
            let goals = year.goalsCompleted.compactMap(year.life.alignment.goal)
            Heading("Goals completed", goals.count).padding(.top, 9)
            ForEach(goals) { goal in
                fact(goal.title, year.life.alignment.aspiration(of: goal)?.title ?? "", isBold: false)
            }
            let dropped = year.goalsDropped.compactMap(year.life.alignment.goal)
            if !dropped.isEmpty {
                Heading("Goals dropped", dropped.count).foregroundStyle(theme.text2).padding(.top, 4)
                ForEach(dropped) { goal in
                    fact(goal.title, year.life.alignment.aspiration(of: goal)?.title ?? "", isBold: false).foregroundStyle(theme.text2)
                }
            }
            Heading("DuoCycles", year.begunCycles.count).padding(.top, 9)
            ForEach(year.begunCycles) { cycle in
                MenuButton(name: "\(cycle.range), \(cycle.score)") {
                    if cycle.lastDay < year.life.today { store.show(.pastDuoCycle(cycle.id), under: $0) } else { store.go(.duoCycle) }
                } label: { fact(cycle.range, cycle.score, isBold: true) }
                let notes = year.life.review(of: cycle.id).notes
                if !notes.isEmpty {
                    Text(notes).lineSpacing(3).foregroundStyle(theme.text2).textSelection(.enabled)
                        .fixedSize(horizontal: false, vertical: true).padding(.bottom, 6)
                }
            }
            Heading("Notables", year.notables.count).padding(.top, 9)
            HStack(spacing: 0) {
                ForEach(Notable.Kind.allCases, id: \.self) { kind in
                    let count = year.notables.count { $0.item.kind == kind }
                    PlainButton("\(count) \(kind.plural)") { store.go(.remembrance(self.year)) } label: {
                        VStack(alignment: .leading, spacing: 0) {
                            Text("\(count)").type(17, 650).frame(height: 22)
                            Text(kind.plural).type(12.5)
                        }.foregroundStyle(count == 0 ? theme.text3 : theme.text2)
                    }
                    if kind != Notable.Kind.allCases.last { Spacer(minLength: 0) }
                }
            }
            let trackers = year.trackers.filter { $0.summary.daysRecorded > 0 }
            Heading("Trackers", trackers.count).padding(.top, 9)
            ForEach(trackers, id: \.summary.tracker) { entry in
                if let tracker = year.life.trackers.first(where: { $0.id == entry.summary.tracker }) {
                    trackerRow(tracker, entry)
                }
            }
        }
    }

    private func total(_ figure: String, _ what: String) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(figure).type(26, 700).kerning(-0.5).frame(height: 30)
            Text(what).foregroundStyle(theme.text2)
        }.frame(maxWidth: .infinity, alignment: .leading).accessibilityElement(children: .combine)
    }
    private func fact(_ left: String, _ right: String, isBold: Bool) -> some View {
        HStack {
            Text(left).lineLimit(1).truncationMode(.tail)
            Spacer()
            Text(right).type(13.5, isBold ? 600 : 400).foregroundStyle(isBold ? theme.text : theme.text2).lineLimit(1)
        }.frame(minHeight: 24)
    }

    private func trackerRow(_ tracker: Tracker, _ entry: YearSnapshot.TrackerYear) -> some View {
        let summary = entry.summary
        let words =
            summary.yesDays.map { "yes on \($0) of \(summary.daysRecorded) days" }
            ?? "average \(summary.text(for: tracker))\(tracker.kind == .scale ? " of 5" : "")"
        let top = tracker.kind == .scale ? 5 : tracker.kind == .yesNo ? 1 : (entry.months.compactMap(\.average).max() ?? 0)
        return HStack(alignment: .bottom) {
            VStack(alignment: .leading, spacing: 0) {
                Text(tracker.name).type(13.5, 600)
                Text(words).foregroundStyle(theme.text2)
            }.lineLimit(1)
            Spacer()
            HStack(spacing: 3) {
                ForEach(0..<12, id: \.self) { month in
                    let value = entry.months[month], words = entry.words(for: month, tracker)
                    VStack(spacing: 3) {
                        UnevenRoundedRectangle(topLeadingRadius: 2, topTrailingRadius: 2)
                            .fill(value.isFromFewDays ? theme.text3.opacity(0.7) : theme.text2)
                            .frame(width: 9, height: top > 0 ? max(1, 26 * (value.average ?? 0) / top) : 1)
                        Text(String("JFMAMJJASOND"[String.Index(utf16Offset: month, in: "JFMAMJJASOND")])).type(10)
                            .foregroundStyle(theme.text3).frame(width: 9, height: 12)
                    }
                    .frame(height: 44, alignment: .bottom).contentShape(.rect).help(words)
                    .accessibilityElement().accessibilityLabel(words).accessibilityHidden(value.average == nil)
                }
            }
        }
        .frame(height: 44)
    }
}

// MARK: Trackers

/// `docs/design.md` section 9.7.
struct TrackersScreen: View {
    @Environment(\.theme) private var theme
    let store: AppStore

    var body: some View {
        if let life = store.life {
            let active = life.activeTrackers, archived = life.trackers.filter(\.isArchived)
            VStack(spacing: 0) {
                HStack(spacing: 8) {
                    IconButton(name: "Back to Week", glyph: .left) { store.go(.week(store.today.monday)) }
                    Text("Trackers").type(20, 650)
                    Text("What you record each day in End of day.").type(15).foregroundStyle(theme.text2).padding(.leading, 14)
                    Spacer()
                    Text("\(active.count) of \(Tracker.maxActive) active").foregroundStyle(theme.text2)
                }
                .modifier(HeaderBar())
                TwoColumns {
                    ScrollView {
                        VStack(alignment: .leading, spacing: 0) {
                            if let weeks = store.trackerWeeks { WeekTable(store: store, life: life, weeks: weeks, rows: weeks.rows(active + archived)) }
                            Heading("Active", active.count).padding(.bottom, 8)
                            if active.isEmpty {
                                Text("No Trackers yet. Add the first at the right.").foregroundStyle(theme.text3)
                            }
                            ForEach(Array(active.enumerated()), id: \.element.id) { index, tracker in
                                TrackerRow(store: store, tracker: tracker, index: index, active: active.count)
                            }
                            if !archived.isEmpty {
                                Heading("Archived", archived.count).padding(.top, 26).padding(.bottom, 8)
                                ForEach(archived) { TrackerRow(store: store, tracker: $0, index: nil, active: active.count) }
                            }
                        }.padding(.horizontal, 24).padding(.vertical, 18)
                    }.scrollIndicators(.never)
                } side: {
                    if active.count >= Tracker.maxActive {
                        Text("Eight is the most at once. Archive one to add another.").foregroundStyle(theme.text2)
                    } else {
                        NewTracker(store: store, life: life)
                    }
                }
            }
        } else {
            Unloaded(store: store, what: "your Trackers") { BlockSkeleton() }
        }
    }

    /// Each Tracker over each week, the average or the yes days.
    private struct WeekTable: View {
        @Environment(\.theme) private var theme
        let store: AppStore
        let life: LifeData
        let weeks: TrackerWeeks
        let rows: [TrackerWeeks.Row]
        var body: some View {
            let cycles = life.trackerCycles
            let index = cycles.firstIndex { $0?.id == asked } ?? cycles.count - 1
            if !rows.isEmpty || cycles.count > 1 {
                HStack(spacing: 8) {
                    Heading(title, "average of each week")
                    Spacer(minLength: 0)
                    if cycles.count > 1 {
                        IconButton(name: "Earlier DuoCycle", glyph: .left, size: 26) { store.go(.trackers(cycles[index - 1]?.id)) }
                            .disabled(index == 0)
                        IconButton(name: "Later DuoCycle", glyph: .right, size: 26) { store.go(.trackers(cycles[index + 1]?.id)) }
                            .disabled(index == cycles.count - 1)
                    }
                }.padding(.bottom, 4)
            }
            if !rows.isEmpty {
                line("") { index in
                    let monday = weeks.mondays[index], isNow = monday == life.today.monday
                    Text(monday.short).type(12.5, isNow ? 650 : 400).foregroundStyle(isNow ? theme.text : theme.text2)
                }.accessibilityHidden(true)
                ForEach(rows) { row in
                    line(row.tracker.name, unit: unit(row.tracker)) { Text(row.figures[$0]) }
                        .overlay(alignment: .top) { theme.line.frame(height: 1) }
                        .accessibilityElement(children: .ignore).accessibilityLabel(row.words)
                }
                Color.clear.frame(height: 26)
            } else if cycles.count > 1 {
                Text("Nothing recorded in these weeks.").foregroundStyle(theme.text3).padding(.bottom, 26)
            }
        }
        /// What was gone to, which `weeks` can still be on its way to.
        private var asked: RecordID<DuoCycle>? {
            if case .trackers(let past) = store.place { past } else { nil }
        }
        private var title: String {
            guard let cycle = weeks.cycle else { return "The last eight weeks" }
            return cycle.id == life.duoCycle?.id ? "This DuoCycle" : "DuoCycle of \(cycle.range(today: life.today))"
        }
        private func unit(_ tracker: Tracker) -> String {
            switch tracker.kind {
            case .number(let unit, _): unit
            case .scale: "of 5"
            case .yesNo: "days"
            }
        }
        private func line(_ name: String, unit: String = "", @ViewBuilder _ cell: @escaping (Int) -> some View) -> some View {
            HStack(spacing: 0) {
                HStack(spacing: 6) {
                    Text(name).type(13.5, 600).lineLimit(1).truncationMode(.tail).help(name)
                    Text(unit).foregroundStyle(theme.text3).fixedSize()
                }.frame(width: 170, alignment: .leading)
                ForEach(0..<DuoCycle.weeks, id: \.self) { index in
                    Group { if index < weeks.mondays.count { cell(index) } else { Color.clear } }
                        .monospacedDigit().lineLimit(1).frame(maxWidth: .infinity, alignment: .trailing)
                }
            }.frame(height: 32)
        }
    }

    private struct TrackerRow: View {
        @Environment(\.theme) private var theme
        let store: AppStore
        let tracker: Tracker
        /// Its place among the active ones.
        let index: Int?
        let active: Int

        var body: some View {
            // The new name while it is being renamed.
            Kept(
                store: store, name: "Name of \(tracker.name)", initial: String?.none,
                isTyped: { $0 != nil && $0 != tracker.name }
            ) { $rename, finish in
                VStack(alignment: .leading, spacing: 0) {
                    HStack(spacing: 0) {
                        HStack(spacing: 4) {
                            if let index {
                                IconButton(name: "Move \(tracker.name) up", glyph: .up, size: 24) {
                                    Task { await store.moveTracker(tracker.id, by: -1) }
                                }.disabled(index == 0)
                                IconButton(name: "Move \(tracker.name) down", glyph: .down, size: 24) {
                                    Task { await store.moveTracker(tracker.id, by: 1) }
                                }.disabled(index == active - 1)
                            } else {
                                Icon(glyph: .archive, size: 16)
                            }
                        }.frame(width: 70, alignment: .leading)
                        if let name = rename {
                            let problem = Tracker.problem(withName: name, among: store.life?.trackers ?? [], except: tracker.id)
                            let submit = {
                                guard problem == nil else { return }
                                Task {
                                    finish(
                                        await store.changeTracker(tracker.id) { tracker, _ in
                                            tracker.with(name: name.trimmingCharacters(in: .whitespaces))
                                        })
                                }
                            }
                            Field(
                                name: "Name of \(tracker.name)", text: Binding(get: { rename ?? "" }, set: { rename = $0 }),
                                isInvalid: problem != nil, height: 32, startsFocused: true, submit: submit
                            ).frame(width: 250)
                            if let problem { ErrorLine(problem).padding(.leading, 8) }
                            Spacer()
                            HStack(spacing: 6) {
                                TextButton(title: "Save", action: submit).disabled(problem != nil)
                                TextButton(title: "Cancel", action: { finish(nil) })
                            }
                        } else {
                            Text(tracker.name).type(14.5, 650).foregroundStyle(index == nil ? theme.text2 : theme.text)
                                .lineLimit(1).frame(width: 162, alignment: .leading).padding(.trailing, 8)
                            Text(tracker.kindName).frame(width: 70, alignment: .leading)
                            Text(tracker.detail).lineLimit(2)
                            Spacer()
                            HStack(spacing: 6) {
                                if index != nil {
                                    TextButton(title: "Rename", name: "Rename \(tracker.name)") { rename = tracker.name }
                                    TextButton(title: "Archive", name: "Archive \(tracker.name)") {
                                        Task { await store.changeTracker(tracker.id) { tracker, _ in tracker.with(isArchived: true) } }
                                    }
                                } else {
                                    TextButton(title: "Restore", name: "Restore \(tracker.name)") {
                                        Task {
                                            await store.changeTracker(tracker.id) { $0.with(isArchived: false, position: $1) }
                                        }
                                    }.disabled(active >= Tracker.maxActive)
                                }
                            }
                        }
                    }
                    .frame(height: 47)
                    if let failure = store.failure, failure.subject == tracker.id.uuid {
                        ErrorLine(failure.message).padding(.bottom, 8)
                    }
                }
                .foregroundStyle(theme.text2).disabled(store.isUnreachable)
                .padding(.top, 1).overlay(alignment: .top) { theme.line.frame(height: 1) }
            }
        }
    }

    private struct NewTracker: View {
        @Environment(\.theme) private var theme
        let store: AppStore
        let life: LifeData
        private struct Draft: Equatable { var name = "", kind = 0, unit = "", decimals = 1, id = RecordID<Tracker>() }

        var body: some View {
            Kept(store: store, name: "New Tracker", initial: Draft(), isTyped: { !$0.name.isEmpty || !$0.unit.isEmpty }) {
                $draft, finish in
                let problem = draft.name.isEmpty ? nil : Tracker.problem(withName: draft.name, among: life.trackers)
                let canCreate = !draft.name.isEmpty && problem == nil && !store.isUnreachable
                let create = {
                    guard canCreate else { return }
                    let kind: Tracker.Kind =
                        [.number(unit: draft.unit.trimmingCharacters(in: .whitespaces), decimals: draft.decimals), .scale, .yesNo][
                            draft.kind]
                    let tracker = Tracker(id: draft.id, name: draft.name.trimmingCharacters(in: .whitespaces), kind: kind)
                    Task {
                        let refusal = await store.change(tracker.id.uuid) { (repository, _) async throws(ServerRefusal) in
                            try await repository.define(tracker)
                        }
                        finish(refusal)
                    }
                }
                VStack(alignment: .leading, spacing: 12) {
                    Text("New Tracker").type(20, 650)
                    row("Name") {
                        Field(
                            name: "Tracker name", text: $draft.name, prompt: "New Tracker", isInvalid: problem != nil,
                            submit: create)
                        if let problem { ErrorLine(problem) }
                    }
                    row("Kind") {
                        SegmentedControl(
                            segments: [(0, "Number"), (1, "Scale"), (2, "Yes/No")], chosen: draft.kind, size: .form,
                            name: "Kind"
                        ) { draft.kind = $0 }
                    }
                    if draft.kind == 0 {
                        row("Unit") {
                            Field(name: "Unit", text: $draft.unit, prompt: "Such as h or km", submit: create).frame(width: 130)
                        }
                        row("Decimals") {
                            SegmentedControl(
                                segments: [(0, "0"), (1, "1"), (2, "2")], chosen: draft.decimals, size: .form,
                                name: "Decimals"
                            ) { draft.decimals = $0 }
                        }
                    }
                    Text("The kind cannot change later. Archive keeps a Tracker’s history.").foregroundStyle(theme.text2)
                    if let failure = store.failure, failure.subject == draft.id.uuid { ErrorLine(failure.message) }
                    TextButton(
                        title: "Create", size: .page, isPrimary: true, name: "Create Tracker", fills: true, action: create
                    ).disabled(!canCreate)
                }
            }
        }
        private func row(_ label: String, @ViewBuilder _ content: () -> some View) -> some View {
            HStack(alignment: .top, spacing: 0) {
                Text(label).foregroundStyle(theme.text2).frame(width: 86, height: 36, alignment: .leading)
                VStack(alignment: .leading, spacing: 5, content: content).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
}
