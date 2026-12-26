import LifeOSDomain
import SwiftUI

extension WeekPlan.Cell {
    /// The overdue Actions share the first chip.
    fileprivate var lines: Int { chips.count + (overdue.isEmpty ? 0 : 1) }
}

/// Where things go in Week. Plain geometry, with no views.
struct WeekLayout {
    static let chip: CGFloat = 25
    static let trackerRow: CGFloat = 23
    /// Chips that Upkeep shows before "2 more".
    static let upkeepLimit = 3

    struct Row {
        let row: WeekPlan.Row
        let y, height: CGFloat
        let limit: Int
        /// Where the line and the first chips run.
        var line: CGFloat { y + 6 + WeekLayout.chip / 2 }
    }

    let starts: [CGFloat]
    let widths: [CGFloat]
    let rows: [Row]
    let trackersTop: CGFloat
    let height: CGFloat

    /// `today` is the open weekday when the week is the current one.
    init(plan: WeekPlan, trackers: Int, today: Int?, width: CGFloat) {
        let calendar = width - Chart.gutter
        widths = (0..<7).map { day in
            guard let today else { return calendar / 7 }
            // In a narrow window, today leaves the other days what a past one takes.
            let past = CGFloat(today) * 84, coming = CGFloat(6 - today), open = min(220, calendar - 6 * 84)
            if day < today { return 84 }
            if day == today { return coming == 0 ? calendar - past : open }
            return (calendar - past - open) / coming
        }
        var x = Chart.gutter
        starts = widths.map { width in defer { x += width }; return x }
        var y: CGFloat = 0, placed: [Row] = []
        for row in plan.rows {
            let limit = row.kind == .upkeep ? Self.upkeepLimit : .max
            let lines = row.cells.map(\.lines), chips = lines.map { min($0, limit) }.max() ?? 0
            // Finished squares and "2 more" go under the chips.
            let hasExtraLine = zip(row.cells, lines).contains { $1 > limit || $1 > 0 && !$0.done.isEmpty }
            let height = max(CGFloat(max(1, chips) + (hasExtraLine ? 1 : 0)) * Self.chip + 12, 60)
            placed.append(Row(row: row, y: y, height: height, limit: limit))
            y += height
        }
        rows = placed
        trackersTop = y
        height = trackers == 0 ? y : y + 10 + CGFloat(trackers) * Self.trackerRow
    }
    func middle(_ day: Int) -> CGFloat { starts[day] + widths[day] / 2 }
}

/// Week: is every Goal moving? `docs/design.md` section 9.2.
struct WeekScreen: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let monday: Day

    private var todayIndex: Int? { monday == store.today.monday ? store.today.weekday : nil }

    var body: some View {
        VStack(spacing: 0) {
            if let week = store.week {
                let plan = WeekPlan(week)
                let trackers = week.life.trackers.filter { tracker in
                    !tracker.isArchived || week.days.contains { $0.values[tracker.id] != nil }
                }
                GeometryReader { space in
                    let layout = WeekLayout(
                        plan: plan, trackers: trackers.count, today: todayIndex, width: space.size.width - 48)
                    VStack(spacing: 0) {
                        header(week, layout)
                        let isWithoutGoals = week.life.alignment.aspirations.isEmpty
                        if isWithoutGoals, plan.isBare {
                            EmptyScreen(title: "No active Goals yet", text: "A week shows how each Goal moves.") {
                                openAlignment(isPrimary: true)
                            }
                        } else {
                            ScrollingContent { width in calendar(week, trackers, layout, width) }
                                .background(alignment: .topLeading) {
                                    if let todayIndex {
                                        theme.panel.frame(width: layout.widths[todayIndex])
                                            .offset(x: 24 + layout.starts[todayIndex])
                                    }
                                }
                                .clipped()
                            if isWithoutGoals {
                                HStack(spacing: 8) {
                                    Text("No active Goals yet").type(13.5, 650)
                                    Text("A week shows how each Goal moves.").foregroundStyle(theme.text2)
                                    Spacer()
                                    openAlignment(isPrimary: false)
                                }
                                .padding(.horizontal, 24).frame(height: 48)
                                .overlay(alignment: .top) { theme.line.frame(height: 1) }
                            }
                        }
                    }
                }
                .overlay(alignment: .bottomTrailing) {
                    // The review covers this corner, and has the notice in it.
                    if let notice = store.notice, !store.isReviewOpen { NoticeBar(store: store, notice: notice) }
                }
                if let reviewed = store.reviewed { WeekFooter(store: store, week: reviewed) }
            } else {
                Unloaded(store: store, what: "this week") { BlockSkeleton() }
            }
        }
    }

    private func openAlignment(isPrimary: Bool) -> some View {
        TextButton(title: "Open the Alignment Zone", size: .page, isPrimary: isPrimary) { store.open(.alignment) }
    }

    // MARK: Header

    private func header(_ week: WeekSnapshot, _ layout: WeekLayout) -> some View {
        HStack(spacing: 0) {
            HStack(spacing: 5) {
                IconButton(name: "Previous week", glyph: .left, size: 26) { store.go(.week(monday.adding(-7))) }
                VStack(spacing: 0) {
                    GoToButton(store: store, title: Day.week(monday, today: store.today), size: 18)
                    if todayIndex == nil {
                        PlainButton { store.go(.week(store.today.monday)) } label: {
                            Text("Back to this week").underline().type(12.5).foregroundStyle(theme.text2).fixedSize()
                        }
                    }
                }
                IconButton(name: "Next week", glyph: .right, size: 26) { store.go(.week(monday.adding(7))) }
            }
            .padding(.trailing, 8).frame(width: Chart.gutter, alignment: .leading)
            ForEach(0..<7, id: \.self) { index in
                dayButton(monday.adding(index), week.days[index]).frame(width: layout.widths[index])
            }
        }
        .modifier(HeaderBar(height: 46))
    }

    private func dayButton(_ day: Day, _ record: WeekSnapshot.DayRecord) -> some View {
        let isToday = day == store.today, isAhead = day > store.today
        return PlainButton("Open \(day.long(today: store.today))") { store.open(day) } label: {
            VStack(alignment: .leading, spacing: 1) {
                HStack(alignment: .firstTextBaseline, spacing: 4) {
                    Text(day.weekdayShort).foregroundStyle(isToday ? theme.onAccent : theme.text2)
                    Text("\(day.dayOfMonth)").type(18, 650)
                        .foregroundStyle(isToday ? theme.onAccent : isAhead ? theme.text2 : theme.text)
                }.frame(height: 18)
                if !isAhead, !record.success.isEmpty {
                    HStack(spacing: 4) {
                        Icon(glyph: .star, size: 12.5, filled: true).foregroundStyle(isToday ? theme.onAccent : theme.star)
                        Text("\(record.successDone) of \(record.success.count)").type(12.5)
                            .foregroundStyle(isToday ? theme.onAccent : theme.text2)
                    }.frame(height: 18)
                }
            }
            .padding(.leading, 8).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
            .background { if isToday { UnevenRoundedRectangle(topLeadingRadius: 8, topTrailingRadius: 8).fill(theme.accent) } }
        }
    }

    // MARK: Calendar

    private func calendar(_ week: WeekSnapshot, _ trackers: [Tracker], _ layout: WeekLayout, _ width: CGFloat) -> some View {
        ZStack(alignment: .topLeading) {
            Canvas { context, _ in
                for placed in layout.rows {
                    context.rule(y: placed.y, width: width, theme.line)
                    guard let hue = hue(placed.row) else { continue }
                    let end = placed.row.lastDay.map(layout.middle) ?? Chart.gutter
                    context.line(Chart.gutter, end, y: placed.line, theme.hue(hue))
                    if placed.row.goesOn { context.line(end, width, y: placed.line, theme.hue(hue), dotted: true) }
                }
                context.rule(y: layout.trackersTop, width: width, theme.line)
            }
            .accessibilityHidden(true)
            ForEach(layout.rows.indices, id: \.self) { row(layout.rows[$0], layout, week) }
            ForEach(Array(trackers.enumerated()), id: \.element.id) { index, tracker in
                trackerRow(week, tracker, layout).offset(
                    y: layout.trackersTop + 6 + CGFloat(index) * WeekLayout.trackerRow)
            }
        }
        .frame(width: width, height: layout.height, alignment: .topLeading)
    }

    private func hue(_ row: WeekPlan.Row) -> Hue? {
        switch row.kind {
        case .goal(_, _, let hue), .noGoal(_, let hue): hue
        case .upkeep: nil
        }
    }

    @ViewBuilder private func row(_ placed: WeekLayout.Row, _ layout: WeekLayout, _ week: WeekSnapshot) -> some View {
        let row = placed.row, hue = hue(row)
        Group {
            switch row.kind {
            case .goal(let goal, let aspiration, _):
                PlainButton([goal.title, row.status].filter { !$0.isEmpty }.joined(separator: ", ")) { store.open(goal) } label: {
                    GutterLabel(
                        hue: hue, small: aspiration.title, title: goal.title, status: row.status,
                        needsAttention: row.needsAttention, height: placed.height - 8)
                }
                if row.needsAttention {
                    // On the day that it plans for, and under what was done today.
                    let day = todayIndex ?? 0, room = layout.starts[6] + layout.widths[6] - layout.starts[day] - 28
                    GoalPlanner(store: store, life: week.life, goal: goal, mostWidth: min(240, room))
                        .patch(todayIndex == nil ? theme.bg : theme.panel)
                        .at(layout.starts[day] + 4, row.cells[day].done.isEmpty ? 3 : 28)
                }
            case .noGoal(let aspiration, _):
                GutterLabel(hue: hue, small: aspiration.title, title: week.life.alignment.missingGoal(of: aspiration.id, today: week.life.today),
                    height: placed.height - 8)
                GoalStarter(store: store, alignment: week.life.alignment, aspiration: aspiration)
                .patch(todayIndex == nil ? theme.bg : theme.panel)
                .at(layout.starts[todayIndex ?? 0] + 4, 3)
            case .upkeep:
                GutterLabel(
                    hue: nil, small: "Upkeep", title: "Not linked to a Goal", status: row.status, height: placed.height - 8)
            }
        }
        .offset(y: placed.y + 4)
        ForEach(0..<7, id: \.self) { day in
            cell(row.cells[day], day, placed, hue, layout, week.life, starred: week.days[day].success)
        }
    }

    @ViewBuilder private func cell(
        _ cell: WeekPlan.Cell, _ day: Int, _ placed: WeekLayout.Row, _ hue: Hue?, _ layout: WeekLayout,
        _ life: LifeData, starred: [RecordID<Action>]
    ) -> some View {
        let date = monday.adding(day), top = placed.y + 7
        let first = cell.overdue.isEmpty ? 0 : 1
        let shown = cell.chips.prefix(placed.limit - first), rest = cell.chips.count - shown.count
        if let action = cell.overdue.first {
            overdue(cell.overdue.count == 1 ? action.title.text : "\(cell.overdue.count) overdue", cell.overdue)
                .at(layout.starts[day] + 4, top, layout.widths[day] - 8, 22)
        }
        // Draws only the chips in sight. An offset would hide from the stack where it is, so padding puts it there.
        LazyVStack(spacing: WeekLayout.chip - 22) {
            ForEach(shown) { chip($0, date, hue, wait: life.wait(of: $0), isStarred: starred.contains($0.id)).frame(height: 22) }
        }
        .frame(width: layout.widths[day] - 8)
        .padding(.leading, layout.starts[day] + 4).padding(.top, top + CGFloat(first) * WeekLayout.chip)
        HStack(spacing: 4) {
            if rest > 0 {
                PlainButton { store.open(date) } label: {
                    Text("\(rest) more").type(12.5).foregroundStyle(theme.text2).padding(.leading, 5).frame(width: 90, alignment: .leading)
                }
            }
            squares(cell, hue, width: layout.widths[day] - (rest > 0 ? 106 : 12))
        }
        .at(layout.starts[day] + 6, top + CGFloat(first + shown.count) * WeekLayout.chip, nil, 22)
    }

    private func chip(_ action: Action, _ day: Day, _ hue: Hue?, wait: String?, isStarred: Bool) -> some View {
        let title = [action.title.text, wait.map { "waiting \($0)" }].compactMap { $0 }.joined(separator: ", ")
        return ChipButton(
            name: "\(title), planned for \(day.long(today: store.today))",
            fill: day > store.today ? theme.bg : theme.chip(hue), edge: day > store.today ? theme.hue(hue) : nil
        ) { store.open(day) } label: {
            HStack(spacing: 5) {
                if isStarred { Icon(glyph: .star, size: 12, filled: true).foregroundStyle(theme.star) }
                if wait != nil { Icon(glyph: .hourglass, size: 12) }
                Text(action.title.text).type(12.5, 550).lineLimit(1).truncationMode(.tail)
            }
        }
        .help(title)
    }

    /// One chip, however many there are. Day lists them.
    private func overdue(_ title: String, _ actions: [Action]) -> some View {
        ChipButton(name: actions.count == 1 ? "\(title), overdue" : title, fill: theme.bg, edge: theme.attention) {
            store.open(store.today)
        } label: {
            Text(title).type(12.5, 550).lineLimit(1).truncationMode(.tail).foregroundStyle(theme.attention)
        }
        .help(actions.map(\.title.text).joined(separator: "\n"))
    }

    /// Done Actions, then the dashed ones that were not.
    private func squares(_ cell: WeekPlan.Cell, _ hue: Hue?, width: CGFloat) -> some View {
        let all = cell.done.map { ($0, true) } + cell.missed.map { ($0, false) }
        let fits = max(1, Int((width + 4) / 18))
        let shown = all.count > fits ? all.prefix(max(0, fits - 1)) : all.prefix(fits)
        return HStack(spacing: 4) {
            ForEach(Array(shown.enumerated()), id: \.offset) { _, item in
                let (action, isDone) = item
                RoundedRectangle(cornerRadius: 3).fill(isDone ? theme.hue(hue) : theme.bg)
                    .overlay {
                        if !isDone {
                            RoundedRectangle(cornerRadius: 3)
                                .strokeBorder(theme.attention, style: StrokeStyle(lineWidth: 1.5, dash: [3, 2]))
                        }
                    }
                    .frame(width: 14, height: 14)
                    .background { RoundedRectangle(cornerRadius: 5).fill(theme.bg).padding(-2) }
                    .help(action.title.text)
                    .accessibilityElement().accessibilityLabel("\(action.title.text), \(isDone ? "done" : "not done")")
            }
            if all.count > shown.count { Text("+\(all.count - shown.count)").type(12).foregroundStyle(theme.text2).patch(theme.bg) }
        }
    }

    // MARK: Trackers

    @ViewBuilder private func trackerRow(_ week: WeekSnapshot, _ tracker: Tracker, _ layout: WeekLayout) -> some View {
        let numbers = week.days.compactMap { record -> Double? in
            if case .number(let text) = record.values[tracker.id] { Double(text) } else { nil }
        }
        let largest = numbers.max() ?? 0
        let summary = week.trackers.first { $0.tracker == tracker.id }?.text(for: tracker) ?? ""
        ZStack(alignment: .topLeading) {
            PlainButton([tracker.name, summary].filter { !$0.isEmpty }.joined(separator: ", ")) { store.go(.trackers()) } label: {
                HStack(spacing: 6) {
                    Text(tracker.name).foregroundStyle(theme.text2).lineLimit(1)
                    if tracker.isArchived { Text("archived").foregroundStyle(theme.text3) }
                    Spacer(minLength: 0)
                    Text(summary).type(13.5, 650)
                }
                .padding(.leading, 14).frame(width: Chart.gutterLabel, height: WeekLayout.trackerRow)
            }
            ForEach(0..<7, id: \.self) { day in
                let date = monday.adding(day), value = week.days[day].values[tracker.id]
                valueCell(tracker, date, value) {
                    switch value {
                    case .number(let text):
                        HStack(spacing: 8) {
                            ZStack(alignment: .leading) {
                                Capsule().fill(theme.raised)
                                Capsule().fill(theme.text2)
                                    .frame(width: largest > 0 ? max(0, (Double(text) ?? 0) / largest) * 46 : 0)
                            }.frame(width: 46, height: 5)
                            Text(tracker.padded(text)).type(12.5).foregroundStyle(theme.text2).fixedSize()
                        }
                    case .scale(let point): Dots(point: point)
                    case .yesNo(true):
                        HStack(spacing: 8) {
                            Icon(glyph: .check, size: 12.5)
                            Text("Yes").type(12.5)
                        }.foregroundStyle(theme.text2)
                    case .yesNo(false): Text("No").type(12.5).foregroundStyle(theme.text3)
                    case nil: EmptyView()
                    }
                }
                .at(layout.starts[day] + 6, 0, layout.widths[day] - 12, WeekLayout.trackerRow)
            }
        }
    }

    /// Opens the day, where the value can be set, also when there is none.
    @ViewBuilder private func valueCell(
        _ tracker: Tracker, _ day: Day, _ value: TrackedValue?, @ViewBuilder _ shown: @escaping () -> some View
    ) -> some View {
        if day > store.today || tracker.isArchived {
            shown()
        } else {
            let words = text(of: value, tracker) ?? "not recorded"
            Hovering { hovering in
                PlainButton("\(tracker.name), \(day.long(today: store.today)), \(words)") { store.open(day) } label: {
                    Group {
                        if value == nil { Text("Add").type(12.5).foregroundStyle(theme.text2).opacity(hovering ? 1 : 0) } else { shown() }
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading).contentShape(.rect)
                }
            }
        }
    }
}

private struct ChipButton<Label: View>: View {
    let name: String
    let fill: Color
    let edge: Color?
    let open: () -> Void
    @ViewBuilder let label: Label
    var body: some View {
        PlainButton(name, action: open) {
            label.padding(.horizontal, 7).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                .background {
                    RoundedRectangle(cornerRadius: 5).fill(fill).strokeBorder(edge ?? .clear, lineWidth: 1.5)
                }
        }
    }
}

// MARK: Weekly review

/// The steps, and how many things two of them found.
private struct ReviewSteps: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let week: WeekSnapshot
    let isWide: Bool
    var isShort = false

    var body: some View {
        ForEach(ReviewStep.allCases, id: \.self) { step in
            let isOn = week.review.done.contains(step), finding = step.finding(in: week.life, for: week.review)
            HStack(alignment: isWide ? .top : .center, spacing: isWide ? 10 : 8) {
                Checkbox(name: step.title, isOn: isOn) { Task { await store.changeReview { $0.toggle(step) } } }
                    .disabled(week.review.isComplete || store.isUnreachable)
                VStack(alignment: .leading, spacing: 0) {
                    Text(isShort ? step.shortTitle : step.title)
                        .foregroundStyle(isOn ? (isWide ? theme.text2 : theme.text3) : theme.text).help(isShort ? step.title : "")
                    if let finding { link(to: finding).type(12.5) }
                }
                .type(isWide ? 13.5 : 12.5).fixedSize(horizontal: false, vertical: true)
            }
            .frame(maxWidth: .infinity, minHeight: isWide ? (finding == nil ? 30 : 44) : nil, alignment: isWide ? .topLeading : .leading)
        }
    }

    @ViewBuilder private func link(to finding: ReviewStep.Finding) -> some View {
        switch finding.place {
        case .gaps(let scope):
            GapCount(
                store: store, gaps: week.life.gaps(scope), scope: scope,
                text: isWide ? finding.text : "\(finding.count) to fix", name: finding.text)
        // Beside that week, the footer has no need to lead there. The drawer is over it.
        case .week(let monday) where isWide || store.place != .week(monday):
            PlainButton(finding.text) { store.go(.week(monday)) } label: {
                Text(isWide ? finding.text : finding.count == 0 ? "Open it" : "\(finding.count) to plan").underline()
                    .foregroundStyle(finding.count == 0 ? theme.text2 : theme.attention)
            }
        case .week: EmptyView()
        }
    }
}

private struct ReviewButton: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let review: WeeklyReview
    var size = TextButton.Size.small
    var body: some View {
        if review.isComplete {
            Text("Complete").type(13.5, 600).foregroundStyle(theme.done).fixedSize()
            TextButton(title: "Reopen", size: size) { Task { await store.changeReview { $0.reopen() } } }
        } else {
            TextButton(title: "Complete", size: size, isPrimary: true, name: "Complete weekly review") {
                Task { await store.changeReview { $0.complete() } }
            }
        }
    }
}

private struct WeekFooter: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    /// The one that the review is of.
    let week: WeekSnapshot
    var body: some View {
        GeometryReader { space in
            // In a narrow window, the whole titles take more lines than there is height for.
            content(isShort: space.size.width < 1150).frame(height: space.size.height)
        }
        .modifier(FooterBar(height: 74))
    }

    private func content(isShort: Bool) -> some View {
        let done = week.review.done.count, written = week.written
        return HStack(spacing: 20) {
            VStack(alignment: .leading, spacing: 0) {
                Text("Weekly review").type(14, 650)
                Group {
                    Text("\(week.monday.short) – \(week.monday.adding(6).short)")
                    if done > 0 { Text("\(done) of \(ReviewStep.allCases.count)") }
                }
                .type(12.5).foregroundStyle(theme.text2)
                // It keeps its room, so that the title stays where it is.
                .opacity(store.isReviewOpen ? 0 : 1).accessibilityHidden(store.isReviewOpen)
            }.fixedSize()
            // The drawer has all of it.
            if !store.isReviewOpen {
                ReviewSteps(store: store, week: week, isWide: false, isShort: isShort)
                VStack(spacing: 3) {
                    TextButton(title: "Open review") { store.openReview() }
                    if !written.isEmpty { Text(written).type(12.5).foregroundStyle(theme.text2) }
                }.fixedSize()
                ReviewButton(store: store, review: week.review).disabled(store.isUnreachable)
            }
        }
    }
}

struct ReviewDrawer: View {
    @Environment(\.theme) private var theme
    @Bindable var store: AppStore
    let week: WeekSnapshot
    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("Weekly review").type(20, 650)
                Spacer()
                IconButton(name: "Close weekly review", glyph: .close) { store.closeReview() }
            }
            // Notes and the buttons stay, however much was written.
            FittingScroll(margin: 4) {
                VStack(alignment: .leading, spacing: 10) {
                    Text(subtitle).foregroundStyle(theme.text2)
                    VStack(alignment: .leading, spacing: 0) { ReviewSteps(store: store, week: week, isWide: true) }
                    Heading("What you did", week.doneCount).padding(.top, 8)
                    let done = week.doneWork
                    if done.isEmpty { Text("No Actions done this week.").foregroundStyle(theme.text3) }
                    ForEach(done, id: \.goal?.id) { doneWork($0) }
                    Text("What you wrote").type(14, 650).padding(.top, 8)
                    let written = week.reflections
                    if written.isEmpty { Text("No reflections this week.").foregroundStyle(theme.text3) }
                    ForEach(written, id: \.day) { day, text in
                        HStack(alignment: .top, spacing: 0) {
                            Text(day.weekdayShort).type(13.5, 600).foregroundStyle(theme.text2)
                                .frame(width: 44, alignment: .leading)
                            Text(text).fixedSize(horizontal: false, vertical: true)
                        }
                    }
                }.frame(maxWidth: .infinity, alignment: .leading)
            }.layoutPriority(1)
            HStack {
                Text("Notes").type(14, 650)
                Spacer()
                SaveStatus(text: store.textStatus)
            }.padding(.top, 8)
            TextArea(
                name: "Weekly notes", text: $store.notes, prompt: "What did this week teach you?", fills: true,
                isReadOnly: week.review.isComplete || store.isCompleting, startsFocused: true, leave: store.saveOpenText
            )
            .frame(minHeight: 70)
            if let notice = store.notice { NoticeLine(store: store, notice: notice) }
            HStack(spacing: 8) {
                if !week.review.done.isEmpty {
                    Text("\(week.review.done.count) of \(ReviewStep.allCases.count) steps checked").foregroundStyle(theme.text2)
                }
                Spacer()
                ReviewButton(store: store, review: week.review, size: .page).disabled(store.isUnreachable)
            }.padding(.top, 6)
        }
        .type(13.5).padding(.horizontal, 22).padding(.vertical, 18).frame(width: 430)
        .frame(maxHeight: .infinity, alignment: .top)
        .background { theme.panel.shadow(color: .black.opacity(0.4), radius: 24, x: -24) }
        .overlay(alignment: .leading) { theme.line.frame(width: 1) }
    }

    private func doneWork(_ work: WeekSnapshot.DoneWork) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            HStack(spacing: 8) {
                Circle().fill(theme.hue(week.life.alignment.hue(of: work.goal))).frame(width: 8, height: 8)
                Text(work.goal?.title ?? "Upkeep").type(12.5, 600).foregroundStyle(theme.text2).lineLimit(1).truncationMode(.tail)
            }
            ForEach(work.lines, id: \.title) { line in
                HStack(alignment: .firstTextBaseline, spacing: 12) {
                    Text(line.title).fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 0)
                    Text(line.when).type(12.5).foregroundStyle(theme.text2).fixedSize()
                }
                .padding(.leading, 16).accessibilityElement(children: .combine)
            }
        }
    }

    private var subtitle: String {
        let range = Day.week(week.monday, today: store.today)
        guard let cycle = week.life.duoCycle, cycle.weekStarts.contains(week.monday) else { return range }
        return "\(range), week \(cycle.week(of: week.monday) + 1) of \(DuoCycle.weeks)"
    }
}
