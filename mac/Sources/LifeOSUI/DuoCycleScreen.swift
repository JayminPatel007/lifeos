import LifeOSDomain
import SwiftUI

/// DuoCycle: will the priorities land in the time left? `docs/design.md` section 9.3.
struct DuoCycleScreen: View {
    @Environment(\.theme) private var theme
    let store: AppStore

    var body: some View {
        if let life = store.life {
            if let cycle = life.duoCycle {
                let plan = CyclePlan(life, cycle)
                ScrollingContent { width in lanes(life, cycle, plan, width) }.showsNotice(of: store)
                footer(life, cycle)
            } else if let next = life.nextDuoCycle {
                EmptyScreen(
                    title: "Your DuoCycle starts on \(next.start.long(today: life.today))",
                    text: next.priorities.map(\.title).joined(separator: "\n")
                ) {
                    HStack(spacing: 10) {
                        editNext(next, .page)
                        planAnother(.page)
                        lastOne(life, .page)
                    }
                }
                .showsNotice(of: store)
            } else {
                EmptyScreen(
                    title: "Nothing is steering these weeks",
                    text: "Pick a Monday and one to three priorities. The next eight weeks count down to them."
                ) {
                    HStack(spacing: 10) {
                        TextButton(title: "New DuoCycle", size: .page, isPrimary: true) { store.dialog = .duoCycle(editing: nil) }
                        lastOne(life, .page)
                    }
                }
                .showsNotice(of: store)
            }
        } else {
            Unloaded(store: store, what: "this DuoCycle") { BlockSkeleton() }
        }
    }

    private func editNext(_ next: DuoCycle, _ size: TextButton.Size) -> some View {
        TextButton(title: "Edit", size: size, name: "Edit the next DuoCycle") { store.dialog = .duoCycle(editing: next) }
            .disabled(store.isUnreachable)
    }

    /// After the last one there is.
    private func planAnother(_ size: TextButton.Size) -> some View {
        TextButton(title: "Plan another", size: size, name: "Plan another DuoCycle") { store.dialog = .duoCycle(editing: nil) }
            .disabled(store.isUnreachable)
    }

    /// The way back, while there is one that is over.
    @ViewBuilder private func lastOne(_ life: LifeData, _ size: TextButton.Size) -> some View {
        if let last = life.pastDuoCycles.last {
            Placed { frame in
                TextButton(title: "Last DuoCycle", size: size) { store.show(.pastDuoCycle(last.id), under: frame()) }
                    .onChange(of: store.keyRequest, initial: true) { _, request in
                        guard let request, case .pastDuoCycle(let id) = request else { return }
                        store.didAnswer(request)
                        store.show(.pastDuoCycle(id), under: frame())
                    }
            }
        }
    }

    // MARK: Lanes

    private enum Item {
        case heading(String, String)
        case priority(CyclePlan.PriorityRow)
        case other(CyclePlan.Lane)
        var height: CGFloat {
            switch self {
            case .heading: 26
            case .priority(let row): row.lane == nil ? 52 : 78
            case .other: 76
            }
        }
        var lane: CyclePlan.Lane? {
            switch self {
            case .heading: nil
            case .priority(let row): row.lane
            case .other(let lane): lane
            }
        }
    }

    private func lanes(_ life: LifeData, _ cycle: DuoCycle, _ plan: CyclePlan, _ width: CGFloat) -> some View {
        let calendar = width - Chart.gutter
        let x = { (day: Day) in Chart.gutter + (CGFloat(cycle.start.days(until: day)) + 0.5) / 56 * calendar }
        let items: [Item] =
            [.heading("Priorities", "\(plan.achieved) of \(plan.priorities.count) achieved")]
            + plan.priorities.map(Item.priority)
            + (plan.others.isEmpty ? [] : [.heading("Other active Goals", "")]) + plan.others.map(Item.other)
        var tops: [CGFloat] = [], y: CGFloat = 0
        for item in items { tops.append(y); y += item.height }
        let height = y, today = x(life.today)
        return ZStack(alignment: .topLeading) {
            Canvas { context, _ in
                for week in 0..<DuoCycle.weeks {
                    context.grid(x: Chart.gutter + CGFloat(week) * calendar / 8, height: height, theme.line)
                }
                context.today(x: today, height: height, theme.text)
                for (item, top) in zip(items, tops) {
                    if case .heading = item {
                        // Headings cover the grid.
                        context.fill(Path(CGRect(x: 0, y: top, width: width, height: item.height)), with: .color(theme.bg))
                    } else {
                        context.rule(y: top, width: width, theme.line)
                    }
                    guard let lane = item.lane else { continue }
                    let y = top + 32, color = theme.hue(lane.hue), end = lane.planned.last.map { x($0.doDate) } ?? today
                    let start = lane.start == cycle.start ? Chart.gutter : min(x(lane.start), end)
                    context.line(start, end, y: y, color)
                    context.line(end, width, y: y, color, dotted: true)
                    for project in lane.targets where !isLate(project) {
                        context.tick(x(project.target), y - 9, y + 22, color)
                    }
                    if lane.targets.contains(where: isLate) { context.tick(today, y - 9, y + 22, theme.attention) }
                    for action in lane.planned { context.planned(x: x(action.doDate), y: y, color, on: theme.bg) }
                }
            }
            .accessibilityHidden(true)
            ForEach(items.indices, id: \.self) { index in
                let item = items[index]
                ZStack(alignment: .topLeading) {
                    gutter(item, life, cycle)
                    if let lane = item.lane { labels(lane, cycle, x, today: today, width: width) }
                }
                .offset(y: tops[index])
            }
        }
        .frame(width: width, height: height, alignment: .topLeading)
    }

    private func isLate(_ project: Project) -> Bool { project.isActive && project.target < store.today }

    @ViewBuilder private func gutter(_ item: Item, _ life: LifeData, _ cycle: DuoCycle) -> some View {
        switch item {
        case .heading(let title, let count):
            HStack(spacing: 8) {
                Heading(title, count)
                if title == "Priorities" {
                    if cycle.isLocked(on: life.today) {
                        Text("Locked since \(cycle.lockDay.dayOfMonth) \(cycle.lockDay.monthName)").foregroundStyle(theme.text3)
                    } else {
                        TextButton(title: "Edit", name: "Edit priorities") { store.dialog = .duoCycle(editing: cycle) }
                    }
                    lastOne(life, .small)
                }
            }.frame(height: 26)
        case .priority(let row):
            HStack(spacing: 10) {
                Checkbox(name: "Mark \(row.priority.title) achieved", isOn: row.priority.isAchieved) {
                    Task { await store.toggleAchieved(row.index, in: cycle.id) }
                }.disabled(store.isUnreachable)
                VStack(alignment: .leading, spacing: 0) {
                    Text(row.priority.title).type(13.5, 650).lineLimit(2).lineSpacing(-1).help(row.priority.title)
                    Text(row.lane?.goal.title ?? (row.priority.isAchieved ? "Achieved" : "No Goal")).type(12.5)
                        .foregroundStyle(theme.text2).lineLimit(1).truncationMode(.tail)
                    if let progress = row.lane?.progress { Text(progress).type(12.5, 600).lineLimit(1) }
                }
            }
            .padding(.leading, 14).frame(width: Chart.gutterLabel, height: item.height - 8, alignment: .leading)
            .overlay(alignment: .leading) { theme.hue(row.lane?.hue).frame(width: 4) }
            .offset(y: 4)
        case .other(let lane):
            PlainButton([lane.goal.title, lane.warning].compactMap { $0 }.joined(separator: ", ")) { store.open(lane.goal) } label: {
                GutterLabel(
                    hue: lane.hue, small: life.alignment.aspiration(of: lane.goal)?.title ?? "", title: lane.goal.title,
                    status: ["Due \(lane.goal.target.short(today: life.today))", lane.progress].compactMap { $0 }.joined(separator: ", "), height: item.height - 8)
            }.offset(y: 4)
        }
    }

    @ViewBuilder private func labels(
        _ lane: CyclePlan.Lane, _ cycle: DuoCycle, _ x: @escaping (Day) -> CGFloat, today: CGFloat, width: CGFloat
    ) -> some View {
        ForEach(lane.weeks, id: \.index) { shown in
            let week = shown.index, count = shown.done, isCurrent = cycle.weekStarts[week] == store.today.monday
            let size = count == 0 ? 8 : min(20 + CGFloat(count) * 2, 40)
            let center = isCurrent ? min(x(cycle.start.adding(week * 7 + 1)), today) : x(cycle.start.adding(week * 7 + 3))
            Group {
                if count > 0 {
                    Text("\(count)").type(12, 700).foregroundStyle(theme.onHue).frame(width: size, height: size)
                        .background(theme.hue(lane.hue), in: .circle)
                } else {
                    Circle().fill(theme.bg).strokeBorder(theme.attention, lineWidth: 2).frame(width: size, height: size)
                }
            }
            .accessibilityElement().accessibilityLabel("Week \(week + 1), \(count) done")
            .offset(x: center - size / 2, y: 32 - size / 2)
        }
        // The next Action gives way to the warning at its right.
        let start = min(today + 6, width - 330)
        HStack(spacing: 12) {
            if let next = lane.work.next {
                HStack(spacing: 4) {
                    Text(next.title.text).lineLimit(1).truncationMode(.tail).help(next.title.text)
                        .foregroundStyle(next.isOverdue(on: store.today) ? theme.attention : theme.text)
                    RestOfWork(work: lane.work)
                }
            }
            Spacer(minLength: 0)
            if let warning = lane.warning { Text(warning).foregroundStyle(theme.attention).fixedSize() }
        }
        .type(12.5).at(start, 3, width - start, 18)
        ForEach(targetLabels(lane, x, today: today), id: \.project.id) { label in
            HStack(spacing: 0) {
                Text(label.text).foregroundStyle(isLate(label.project) ? theme.attention : theme.text)
                if !label.project.isActive { Text(", \(label.project.status.name)").foregroundStyle(theme.text3) }
            }
            .type(12.5).fixedSize().help(label.text)
            .at(label.x, 41, nil, 18)
        }
    }

    private struct TargetLabel { let project: Project, text: String, x: CGFloat }

    /// The earlier of two labels that would touch. The later one's tick stays.
    private func targetLabels(_ lane: CyclePlan.Lane, _ x: (Day) -> CGFloat, today: CGFloat) -> [TargetLabel] {
        var end = Chart.gutter
        return lane.targets.sorted { $0.target < $1.target }.compactMap { project in
            let text =
                "\(project.title), " + (isLate(project) ? late(project.target, store.today) : project.target.short)
            let status = project.isActive ? "" : ", \(project.status.name)"
            let width = Fonts.width(text + status, 12.5), tick = isLate(project) ? today : x(project.target)
            let left = tick - 6 - width
            guard left >= end else { return nil }
            end = tick + 6
            return TargetLabel(project: project, text: text, x: left)
        }
    }

    // MARK: Footer

    private func footer(_ life: LifeData, _ cycle: DuoCycle) -> some View {
        let gaps = life.gaps, shown = gaps.prefix(3)
        return HStack(alignment: .top, spacing: 40) {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 8) {
                    Heading("Needs attention", gaps.count)
                    if gaps.count > shown.count {
                        MenuButton(name: "All that needs attention") { store.show(.gaps(.all), under: $0) } label: {
                            Text("\(gaps.count - shown.count) more").underline().foregroundStyle(theme.text2)
                        }
                    }
                }.padding(.bottom, 8)
                if gaps.isEmpty { Text("Every Goal has a next Action.").foregroundStyle(theme.text3) }
                ForEach(shown) { GapRow(store: store, life: life, gap: $0) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            VStack(alignment: .leading, spacing: 0) {
                Heading("Weekly reviews", "\(store.completedReviews.count) of \(DuoCycle.weeks)").padding(.bottom, 8)
                HStack(spacing: 6) {
                    ForEach(Array(cycle.weekStarts.enumerated()), id: \.offset) { index, week in reviewBox(index, week) }
                }
                HStack {
                    if let next = life.nextDuoCycle {
                        Text("The next DuoCycle starts on \(next.start.long(today: life.today)).")
                        Spacer()
                        editNext(next, .small)
                        planAnother(.small)
                    } else {
                        Text("The next DuoCycle can start on \(cycle.lastDay.adding(1).long(today: life.today)).")
                        Spacer()
                        TextButton(title: "Plan it", name: "Plan the next DuoCycle") { store.dialog = .duoCycle(editing: nil) }
                            .disabled(store.isUnreachable)
                    }
                }
                .foregroundStyle(theme.text2).padding(.top, 14)
            }
            .frame(width: 440, alignment: .leading)
        }
        .padding(.top, 14).frame(maxHeight: .infinity, alignment: .top)
        .modifier(FooterBar(height: 184))
    }

    private func reviewBox(_ index: Int, _ week: Day) -> some View {
        let isDone = store.completedReviews.contains(week), isCurrent = week == store.today.monday
        return PlainButton("Week \(index + 1) review, \(isDone ? "complete" : "open")") { store.go(.week(week)) } label: {
            VStack(spacing: 4) {
                Group {
                    if isDone { Icon(glyph: .check) } else { Text("\(index + 1)").type(12, 500) }
                }
                .foregroundStyle(isDone ? theme.onHue : isCurrent ? theme.text : theme.text3)
                .frame(maxWidth: .infinity).frame(height: 30)
                .background {
                    RoundedRectangle(cornerRadius: 6).fill(isDone ? theme.done : .clear)
                        .strokeBorder(isDone ? .clear : isCurrent ? theme.text : theme.text3, lineWidth: isCurrent ? 2 : 1)
                }
                Text(week.short).type(12).foregroundStyle(theme.text3).lineLimit(1)
            }
        }
    }
}
