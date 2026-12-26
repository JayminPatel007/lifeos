import LifeOSDomain
import SwiftUI

/// Overview, then one tab per Life Aspiration.
private struct AlignmentTabs: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let life: LifeData
    let current: LifeAspiration?

    var body: some View {
        GeometryReader { space in
            // The sentence at the right goes first when the tabs need its room.
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 6) {
                    tabs()
                    Spacer(minLength: 18)
                    if let why = current?.why { Text(why).foregroundStyle(theme.text2).fixedSize() }
                }
                HStack(spacing: 6) { tabs() }.frame(maxWidth: .infinity, alignment: .leading)
                HStack(spacing: 12) {
                    ScrollViewReader { reader in
                        ScrollView(.horizontal) { HStack(spacing: 6) { tabs(in: reader) } }.scrollIndicators(.never)
                    }
                    all
                }
            }
            .frame(width: space.size.width, height: 47)
        }
        .modifier(HeaderBar(height: 48))
    }

    /// Where the tabs scroll, this says that there are more, and leads to each.
    private var all: some View {
        let aspirations = life.alignment.aspirations
        return MenuButton(name: "All \(aspirations.count) Life Aspirations") { frame in
            store.show(
                .choices(
                    aspirations.map { aspiration in
                        Choice(title: aspiration.title, isOn: aspiration.id == current?.id) { store.go(.aspiration(aspiration.id)) }
                    }), under: frame)
        } label: {
            HStack(spacing: 5) {
                Text("All \(aspirations.count)").type(13.5, 600)
                Icon(glyph: .down)
            }
            .fixedSize().foregroundStyle(theme.text).padding(.horizontal, 12).frame(height: 32)
            .background(theme.raised, in: .rect(cornerRadius: 8))
        }
    }

    /// Where they scroll, the current one comes into sight when it becomes current and when its width changes.
    @ViewBuilder private func tabs(in reader: ScrollViewProxy? = nil) -> some View {
        tab("Overview", hue: nil, isOn: current == nil) { store.go(.overview) }
        ForEach(life.alignment.aspirations) { aspiration in
            let isOn = aspiration.id == current?.id
            tab(aspiration.title, hue: life.alignment.hue(of: aspiration.id), of: aspiration, isOn: isOn) {
                store.go(.aspiration(aspiration.id))
            }
            .onGeometryChange(for: CGFloat?.self) { isOn ? $0.size.width : nil } action: {
                if $0 != nil { reader?.scrollTo(aspiration.id) }
            }
        }
    }

    /// The title opens the Life Aspiration, and the count the list of what it counts.
    private func tab(
        _ title: String, hue: Hue?, of aspiration: LifeAspiration? = nil, isOn: Bool, open: @escaping () -> Void
    ) -> some View {
        let scope = aspiration.map { Gap.Scope.aspiration($0.id) }, gaps = scope.map(life.gaps) ?? []
        let isInactive = aspiration?.isActive == false
        return HStack(spacing: 0) {
            PlainButton(isInactive ? "\(title), inactive" : gaps.isEmpty ? title : "\(title), \(gaps.count) to fix", action: open) {
                HStack(spacing: 8) {
                    if let hue { Circle().fill(theme.hue(hue)).frame(width: 10, height: 10) }
                    Text(title).type(13.5, isOn ? 650 : 550)
                    if isOn, isInactive { Text("Inactive").type(13.5).foregroundStyle(theme.text3) }
                }
                .foregroundStyle(isOn ? theme.text : isInactive ? theme.text3 : theme.text2)
                .padding(.leading, 13).padding(.trailing, gaps.isEmpty ? 13 : 8).frame(height: 32)
            }
            .accessibilityAddTraits(isOn ? .isSelected : [])
            if let scope, !gaps.isEmpty {
                GapCount(
                    store: store, gaps: gaps, scope: scope, text: isOn ? "\(gaps.count) to fix" : "\(gaps.count)",
                    name: "What to fix in \(title)"
                )
                .type(13.5, 650).padding(.trailing, 13)
            }
        }
        .fixedSize().background(isOn ? theme.raised : .clear, in: .rect(cornerRadius: 8))
    }
}

// MARK: Overview

/// Purpose, Pillars, and every Life Aspiration. `docs/design.md` section 9.5.
struct OverviewScreen: View {
    @Environment(\.theme) private var theme
    let store: AppStore

    var body: some View {
        if let life = store.life, let pillars = store.pillars {
            AlignmentTabs(store: store, life: life, current: nil)
            ScrollingContent { _ in
                VStack(alignment: .leading, spacing: 0) {
                    purpose(pillars).padding(.bottom, 34)
                    Heading("Life Aspirations", life.alignment.aspirations.count).padding(.bottom, 10)
                    ForEach(life.alignment.aspirations) { row($0, life) }
                    if life.alignment.aspirations.isEmpty {
                        VStack(alignment: .leading, spacing: 4) {
                            Text("Your Goals go under Life Aspirations, so start with one.").type(15, 600)
                            Text(
                                "A Life Aspiration is a direction, such as “Health that lasts”. A Goal is a step toward it with a date, such as “Run a 10K by June”."
                            ).foregroundStyle(theme.text2)
                        }
                        .padding(.bottom, 14)
                    }
                    NewAspiration(store: store)
                    upkeep(life).padding(.top, 34)
                }
                .padding(.vertical, 22)
            }
            .showsNotice(of: store)
            .overlay(alignment: .top) { theme.line.frame(height: 1) }
        } else {
            Unloaded(store: store, what: "the Alignment Zone") { BlockSkeleton() }
        }
    }

    private func purpose(_ pillars: PillarsAndPurpose) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text("Purpose").foregroundStyle(theme.text2)
                Spacer()
                if !pillars.purpose.isEmpty {
                    TextButton(title: "Edit", name: "Edit Purpose and Pillars") { store.dialog = .purpose(pillars) }
                }
            }.frame(height: 24)
            Text(pillars.purpose.isEmpty ? "What is your life for?" : pillars.purpose)
                .type(26, 600).kerning(-0.3).lineSpacing(5).frame(maxWidth: 900, alignment: .leading)
                .fixedSize(horizontal: false, vertical: true).padding(.top, 6).padding(.bottom, 16)
            if pillars.purpose.isEmpty {
                TextButton(title: "Write your Purpose", size: .page, isPrimary: true) { store.dialog = .purpose(pillars) }
                    .padding(.bottom, 16)
            }
            HStack(spacing: 20) {
                if !pillars.pillars.isEmpty {
                    Text("Pillars").foregroundStyle(theme.text2)
                    ForEach(pillars.pillars, id: \.self) { Text($0).type(14, 600).lineLimit(1) }
                }
                TextButton(title: "Guiding Principles") { store.go(.principles()) }
            }
            .frame(height: 30)
        }
    }

    private func row(_ aspiration: LifeAspiration, _ life: LifeData) -> some View {
        let active = life.alignment.goals.count { $0.aspiration == aspiration.id && $0.isActive }
        let scope = Gap.Scope.aspiration(aspiration.id), found = life.gaps(scope), gaps = found.count
        let goals = active == 0 ? "No active Goal" : "\(active) active Goal\(active == 1 ? "" : "s")"
        let state = gaps > 0 ? "\(gaps) to fix" : aspiration.isActive ? "Nothing left out" : "Inactive"
        return Hovering { hovering in
            PlainButton("\(aspiration.title), \(goals), \(state)") { store.go(.aspiration(aspiration.id)) } label: {
                HStack(spacing: 16) {
                    RoundedRectangle(cornerRadius: 1).fill(theme.hue(life.alignment.hue(of: aspiration.id)))
                        .frame(width: 4, height: 42)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(aspiration.title).type(15, 650)
                        if !aspiration.why.isEmpty { Text(aspiration.why).foregroundStyle(theme.text2) }
                    }.lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                    Text(goals).foregroundStyle(active == 0 && aspiration.isActive ? theme.attention : theme.text2)
                        .frame(width: 130, alignment: .leading)
                    Text(gaps > 0 ? "" : state).foregroundStyle(theme.text3).frame(width: 130, alignment: .leading)
                    Icon(glyph: .right).frame(width: 16)
                }
                .frame(height: 57).background(hovering ? theme.panel : .clear)
                .padding(.top, 1).overlay(alignment: .top) { theme.line.frame(height: 1) }
            }
            // Beside the row's own button, because a button inside another cannot be pressed.
            .overlay(alignment: .trailing) {
                if gaps > 0 {
                    GapCount(
                        store: store, gaps: found, scope: scope, text: state, name: "What to fix in \(aspiration.title)"
                    )
                    .frame(width: 130, alignment: .leading).padding(.trailing, 32)
                }
            }
        }
    }

    /// The Routines that serve no Goal, which no Life Aspiration has.
    private func upkeep(_ life: LifeData) -> some View {
        let routines = life.alignment.upkeepRoutines
        return VStack(alignment: .leading, spacing: 0) {
            Heading("Upkeep", routines.count).padding(.bottom, 4)
            Text("Routines that serve no Goal, such as “Take the bins out” every Tuesday.").foregroundStyle(theme.text2)
                .padding(.bottom, 10)
            ForEach(routines) { UpkeepRow(store: store, life: life, routine: $0) }
            TextButton(title: "New Routine", size: .page) { store.dialog = .routine(nil, editing: nil) }
                .disabled(store.isUnreachable).padding(.top, 14)
                .frame(maxWidth: .infinity, alignment: .leading).overlay(alignment: .top) { theme.line.frame(height: 1) }
        }
    }

    private struct UpkeepRow: View {
        @Environment(\.theme) private var theme
        let store: AppStore
        let life: LifeData
        let routine: Routine
        var body: some View {
            HStack(spacing: 16) {
                Icon(glyph: .routine).foregroundStyle(theme.text2).frame(width: 16)
                VStack(alignment: .leading, spacing: 1) {
                    Text(routine.title).type(14, routine.isActive ? 650 : 500)
                        .foregroundStyle(routine.isActive ? theme.text : theme.text2).help(routine.title)
                    if let failure = store.failure, failure.subject == routine.id.uuid {
                        ErrorLine(failure.message)
                    } else {
                        HStack(spacing: 20) {
                            Text(routine.days.summary)
                            Text(lastDone(life.lastDone(of: routine), life, named: false))
                        }
                        .foregroundStyle(theme.text2)
                    }
                }
                .lineLimit(1).truncationMode(.tail).frame(maxWidth: .infinity, alignment: .leading)
                RoutineToday(store: store, life: life, routine: routine).frame(width: 122, alignment: .leading)
                HStack(spacing: 6) {
                    if store.saving.contains(routine.id.uuid) { Text("Saving…").foregroundStyle(theme.text2) } else {
                        button("Edit") { store.dialog = .routine(nil, editing: routine) }
                        ForEach(routine.changes, id: \.verb) { change in
                            button(change.verb) { Task { await store.change(routine, by: change) } }
                        }
                    }
                }
                .frame(width: 170, alignment: .trailing)
            }
            .frame(height: 57).padding(.top, 1).overlay(alignment: .top) { theme.line.frame(height: 1) }
        }
        private func button(_ title: String, _ run: @escaping () -> Void) -> some View {
            TextButton(title: title, size: .footer, name: "\(title), \(routine.title)", action: run).disabled(store.isUnreachable)
        }
    }

    private struct NewAspiration: View {
        @Environment(\.theme) private var theme
        let store: AppStore
        private struct Draft: Equatable { var title = "", why = "" }
        var body: some View {
            Kept(store: store, name: "New Life Aspiration", initial: Draft(), isTyped: { !$0.title.isEmpty || !$0.why.isEmpty }) {
                $draft, finish in
                let title = try? Title(draft.title)
                let create = {
                    guard let title else { return }
                    let new = LifeAspiration(
                        id: RecordID(), title: title.text,
                        why: draft.why.trimmingCharacters(in: .whitespacesAndNewlines), isActive: true)
                    Task {
                        let refusal = await store.change { (repository, _) async throws(ServerRefusal) in
                            try await repository.create(new)
                        }
                        finish(refusal)
                    }
                }
                VStack(alignment: .leading, spacing: 5) {
                    HStack(spacing: 8) {
                        Field(
                            name: "New Life Aspiration", text: $draft.title, prompt: "New Life Aspiration", submit: create
                        ).frame(width: 300)
                        Field(name: "Why it matters", text: $draft.why, prompt: "Why it matters", submit: create)
                        TextButton(title: "Create", size: .page, isPrimary: true, name: "Create Life Aspiration", action: create)
                            .disabled(title == nil || store.isUnreachable)
                    }
                    if let failure = store.failure, store.dialog == nil { ErrorLine(failure.message) }
                }
                .padding(.top, 14).overlay(alignment: .top) { theme.line.frame(height: 1) }
            }
        }
    }
}

// MARK: Guiding Principles

/// One page to read. `docs/design.md` section 9.5.
struct PrinciplesScreen: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let isFromDay: Bool

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                IconButton(name: isFromDay ? "Back to Day" : "Back to Overview", glyph: .left) {
                    store.go(isFromDay ? .day(store.today) : .overview)
                }
                Text("Guiding Principles").type(20, 650).accessibilityAddTraits(.isHeader)
                Spacer()
                if let page = store.principles, !page.isEmpty {
                    TextButton(title: "Edit", size: .page, name: "Edit Guiding Principles") { store.dialog = .principles(page) }
                        .disabled(store.isUnreachable)
                }
            }
            .modifier(HeaderBar())
            if let page = store.principles {
                if page.isEmpty {
                    EmptyScreen(title: "What do you live by?", text: "Write a page to read in the morning.") {
                        TextButton(title: "Write your Guiding Principles", size: .page, isPrimary: true) {
                            store.dialog = .principles(page)
                        }
                        .disabled(store.isUnreachable)
                    }
                } else {
                    ScrollingContent { _ in
                        Text(page.text).type(16).lineSpacing(7).textSelection(.enabled)
                            .frame(maxWidth: 660, alignment: .leading).fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: .infinity).padding(.vertical, 32)
                    }
                    .overlay(alignment: .top) { theme.line.frame(height: 1) }
                }
            } else {
                Unloaded(store: store, what: "your Guiding Principles") { BlockSkeleton() }
            }
        }
    }
}

// MARK: One Life Aspiration

/// The two time scales beside the tree: weeks, then ten months.
struct AspirationCalendar {
    static let left: CGFloat = 452
    let weeks: [Day]
    let months: [Day]
    let today: Day
    let hasDuoCycle: Bool
    let width: CGFloat

    /// From this week to the end of the DuoCycle, and never less than two weeks.
    init(today: Day, duoCycle: DuoCycle?, width: CGFloat) {
        let count = duoCycle.map { max(2, today.monday.days(until: $0.lastDay) / 7 + 1) } ?? 4
        weeks = (0..<count).map { today.monday.adding($0 * 7) }
        var month = weeks.last!.adding(7).firstOfMonth
        months = (0..<10).map { _ in defer { month = month.firstOfNextMonth }; return month }
        (self.today, hasDuoCycle, self.width) = (today, duoCycle != nil, width)
    }
    /// The months keep some room of their own.
    var week: CGFloat { min(78, (width - Self.left - 120) / CGFloat(weeks.count)) }
    var monthsLeft: CGFloat { Self.left + CGFloat(weeks.count) * week }
    var monthWidth: CGFloat { (width - monthsLeft) / 10 }
    /// Every so many months has its name, so that no name is over the next one.
    var monthStep: Int { Int((28 / monthWidth).rounded(.up)) }
    /// The first day after the weeks.
    var end: Day { weeks.last!.adding(7) }

    func x(_ day: Day) -> CGFloat {
        if day < end { return Self.left + (CGFloat(weeks[0].days(until: day)) + 0.5) / 7 * week }
        let first = months[0]
        let index = (day.year - first.year) * 12 + day.month - first.month
        guard index < months.count else { return width }
        let length = day.firstOfMonth.days(until: day.firstOfNextMonth)
        return monthsLeft + (CGFloat(index) + CGFloat(day.dayOfMonth) / CGFloat(length)) * monthWidth
    }
    func isBeyond(_ day: Day) -> Bool { day >= months.last!.firstOfNextMonth }
    var todayX: CGFloat { x(today) }
}

/// What feeds each Goal, and what is missing? `docs/design.md` section 9.6.
struct AspirationScreen: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let id: RecordID<LifeAspiration>
    private static let row: CGFloat = 38
    /// An inactive one asks for nothing.
    private var attention: Color {
        store.life?.alignment.aspiration(id)?.isActive == false ? theme.text3 : theme.attention
    }

    var body: some View {
        if let life = store.life, let aspiration = life.alignment.aspiration(id), let hue = life.alignment.hue(of: id) {
            let plan = AspirationPlan(life, aspiration)
            VStack(spacing: 0) {
                AlignmentTabs(store: store, life: life, current: aspiration)
                if plan.goals.isEmpty {
                    EmptyScreen(
                        title: aspiration.isActive ? "No Goal serves this yet" : "This Life Aspiration is inactive",
                        text: aspiration.isActive
                            ? "What would make “\(aspiration.title)” truer by the end of the year?"
                            : "“\(aspiration.title)” asks for nothing until you make it active."
                    ) {
                        HStack(spacing: 8) {
                            TextButton(title: "Add a Goal", size: .page, isPrimary: aspiration.isActive) {
                                store.dialog = .goal(aspiration, editing: nil)
                            }
                            ActivityButton(store: store, aspiration: aspiration, size: .page)
                        }
                    }
                    .showsNotice(of: store)
                } else {
                    GeometryReader { space in
                        let calendar = AspirationCalendar(
                            today: life.today, duoCycle: life.duoCycle, width: space.size.width - 48)
                        VStack(spacing: 0) {
                            axis(calendar)
                            ScrollViewReader { reader in
                                ScrollingContent { _ in tree(life, aspiration, plan, hue, calendar) }
                                    // The arrow keys and a search can select a row that is out of sight.
                                    .task(id: chosen(plan)) { if let node = chosen(plan) { reader.scrollTo(node) } }
                            }
                        }
                    }
                    .showsNotice(of: store)
                    footer(life, aspiration, plan)
                }
            }
        } else {
            Unloaded(store: store, what: "this Life Aspiration") { BlockSkeleton() }
        }
    }

    private func axis(_ calendar: AspirationCalendar) -> some View {
        ZStack(alignment: .topLeading) {
            Text("Goals").at(0, 2)
            Text("Projects and Routines").at(234, 2)
            Text(calendar.hasDuoCycle ? "This DuoCycle" : "Next four weeks").type(12, 650).foregroundStyle(theme.text)
                .at(AspirationCalendar.left, 2)
            Text("After it").type(12, 650).foregroundStyle(theme.text2).at(calendar.monthsLeft, 2)
            ForEach(Array(calendar.weeks.enumerated()), id: \.offset) {
                Text($1.short).at(AspirationCalendar.left + CGFloat($0) * calendar.week, 21)
            }
            ForEach(Array(calendar.months.enumerated()), id: \.offset) {
                if $0 % calendar.monthStep == 0, CGFloat(10 - $0) * calendar.monthWidth >= 24 {
                    Text($1.monthName.prefix(3)).at(calendar.monthsLeft + CGFloat($0) * calendar.monthWidth, 21)
                }
            }
        }
        .type(12).foregroundStyle(theme.text3).lineLimit(1)
        .frame(width: calendar.width, height: 42, alignment: .topLeading).accessibilityHidden(true)
    }

    // MARK: Tree and calendar

    private struct Placed {
        let branch: AspirationPlan.Branch
        let y, height: CGFloat
        var middle: CGFloat { y + height / 2 }
    }

    private func tree(
        _ life: LifeData, _ aspiration: LifeAspiration, _ plan: AspirationPlan, _ hue: Hue, _ calendar: AspirationCalendar
    ) -> some View {
        var y: CGFloat = 4
        let goals = plan.goals.map { branch in
            let height = CGFloat(max(1, branch.children.count)) * Self.row
            defer { y += height + 10 }
            return Placed(branch: branch, y: y, height: height)
        }
        let under = y + 8, height = max(under + 36, 120), color = theme.hue(hue), selected = selected(plan)
        return ZStack(alignment: .topLeading) {
            Canvas { context, _ in
                context.fill(
                    Path(
                        CGRect(
                            x: AspirationCalendar.left, y: 0, width: calendar.monthsLeft - AspirationCalendar.left,
                            height: height)), with: .color(theme.panel))
                for index in calendar.weeks.indices {
                    context.grid(
                        x: AspirationCalendar.left + CGFloat(index) * calendar.week, height: height, theme.line)
                }
                for index in calendar.months.indices {
                    context.grid(x: calendar.monthsLeft + CGFloat(index) * calendar.monthWidth, height: height, theme.line)
                }
                context.today(x: calendar.todayX, height: height, theme.text)
                for goal in goals { draw(goal, life, color, calendar, in: context) }
            }
            .accessibilityHidden(true)
            places(of: plan)
            ForEach(goals, id: \.branch.goal.id) { goal in
                goalNode(goal, hue, life, selected)
                goalLabel(goal, calendar)
                if goal.branch.children.isEmpty, goal.branch.goal.isAhead { emptySlot(goal) }
                ForEach(Array(goal.branch.children.enumerated()), id: \.offset) { index, child in
                    let middle = goal.y + CGFloat(index) * Self.row + Self.row / 2
                    childNode(child, hue, isActive: goal.branch.isActive(child), selected).at(234, middle - 15, 204, 30)
                    label(child, of: goal.branch.goal, life, calendar, middle)
                }
            }
        }
        .overlay(alignment: .topLeading) {
            HStack(spacing: 12) {
                ActivityButton(store: store, aspiration: aspiration, size: .footer)
                if !aspiration.isActive { Text("It asks for nothing until then.").foregroundStyle(theme.text3).fixedSize() }
            }
            .at(0, under)
        }
        .frame(width: calendar.width, height: height, alignment: .topLeading)
    }

    /// Where each row is, for the scroll view. It does not see the offset that a row is drawn at.
    private func places(of plan: AspirationPlan) -> some View {
        VStack(spacing: 10) {
            ForEach(plan.goals, id: \.goal.id) { branch in
                VStack(spacing: 0) {
                    ForEach(Array(branch.children.enumerated()), id: \.offset) { _, child in
                        Color.clear.frame(height: Self.row).id(node(child))
                    }
                    if branch.children.isEmpty { Color.clear.frame(height: Self.row) }
                }
                .id(AppStore.Node.goal(branch.goal.id))
            }
        }
        .frame(width: 1).padding(.top, 4).allowsHitTesting(false).accessibilityHidden(true)
    }

    private func draw(
        _ goal: Placed, _ life: LifeData, _ color: Color, _ calendar: AspirationCalendar, in context: GraphicsContext
    ) {
        let isLive = goal.branch.goal.isAhead
        let target = calendar.x(max(goal.branch.goal.target, life.today)), quiet = color.opacity(0.4)
        if isLive, !calendar.isBeyond(goal.branch.goal.target) {
            context.tick(
                target, goal.y + 4, goal.y + goal.height - 4,
                goal.branch.goal.target < life.today
                    ? attention : goal.branch.goal.isActive ? color : color.opacity(0.5), width: 3)
        }
        if goal.branch.children.isEmpty, isLive {
            context.curve(CGPoint(x: 196, y: goal.middle), CGPoint(x: 234, y: goal.middle), quiet, width: 1.5)
        }
        for (index, child) in goal.branch.children.enumerated() {
            let y = goal.y + CGFloat(index) * Self.row + Self.row / 2, today = calendar.todayX
            let isActive = goal.branch.isActive(child)
            context.curve(
                CGPoint(x: 196, y: goal.middle), CGPoint(x: 234, y: y), isActive ? color : quiet,
                width: isActive ? 2.5 : 1.5)
            switch child {
            case .project(let project):
                guard !project.isOver else { continue }
                let isLate = project.isActive && project.target < life.today
                let end = calendar.x(max(project.target, life.today))
                let work = life.work(in: project), planned = work.ahead.filter { $0.doDate >= life.today }
                if project.isActive, work.isEmpty {
                    context.line(438, today, y: y, color)
                    var path = Path()
                    path.move(to: CGPoint(x: today + 8, y: y))
                    path.addLine(to: CGPoint(x: max(end, today + 8), y: y))
                    context.stroke(path, with: .color(attention), style: StrokeStyle(lineWidth: 2, dash: [3, 6]))
                } else if project.isActive {
                    let last = planned.last.map { calendar.x($0.doDate) } ?? today
                    context.line(438, last, y: y, color)
                    context.line(last, end, y: y, color, dotted: true)
                    for action in planned {
                        context.planned(x: calendar.x(action.doDate), y: y, color, on: theme.panel)
                    }
                } else {
                    context.line(438, end, y: y, color, dotted: true)
                }
                if !calendar.isBeyond(project.target) {
                    context.tick(end, y - 8, y + 8, isLate ? attention : color)
                }
            case .routine(let routine):
                guard routine.status != .dropped else { continue }
                guard isActive || !dots(of: routine, life, calendar).isEmpty else {
                    if isLive { context.line(438, target, y: y, color, dotted: true) }
                    continue
                }
                let y = y - Self.lift(dots(of: routine, life, calendar), calendar)
                for day in dots(of: routine, life, calendar) {
                    let x = calendar.x(day)
                    context.fill(Path(ellipseIn: CGRect(x: x - 1.6, y: y - 1.6, width: 3.2, height: 3.2)), with: .color(color))
                }
            }
        }
    }

    /// The days that `routine` comes on, in the weeks of the calendar.
    private func dots(of routine: Routine, _ life: LifeData, _ calendar: AspirationCalendar) -> [Day] {
        life.planned(of: routine).map(\.doDate).filter { $0 < calendar.end }
    }
    /// How far the dots go up, so that what the row says is under them and covers none.
    private static func lift(_ dots: [Day], _ calendar: AspirationCalendar) -> CGFloat {
        dots.contains { $0 > calendar.today } ? 13 : 0
    }

    // MARK: Nodes

    private func box(_ hue: Hue, isActive: Bool, isDry: Bool = false, isSelected: Bool) -> some View {
        RoundedRectangle(cornerRadius: 9).fill(isActive && !isDry ? theme.card(hue) : theme.bg)
            .strokeBorder(
                isDry ? attention : isActive ? theme.hue(hue) : theme.line,
                style: StrokeStyle(lineWidth: isActive ? 1.5 : 1, dash: isDry ? [4.5, 3] : []))
            .overlay {
                if isSelected { RoundedRectangle(cornerRadius: 12).strokeBorder(theme.text, lineWidth: 2).padding(-3) }
            }
    }

    private func goalNode(_ placed: Placed, _ hue: Hue, _ life: LifeData, _ selected: AppStore.Node?) -> some View {
        let goal = placed.branch.goal, height = min(placed.height - 6, 62), isUnplanned = life.isUnplanned(goal)
        let status: String? =
            isUnplanned
            ? "Nothing planned"
            : goal.status == .completed || goal.status == .dropped
            ? goal.status.name
            : height > 40 && goal.status == .notStarted && goal.startsOn != nil
            ? goal.state(today: life.today)
            : height > 40
                ? goal.target < life.today
                    ? late(goal.target, life.today)
                    : "\(goal.target.short(today: life.today)), \(life.today.days(until: goal.target)) days to go" : nil
        return PlainButton("Goal \(goal.title), \(goal.status.name)") { store.node = .goal(goal.id) } label: {
            VStack(alignment: .leading, spacing: 0) {
                Text(goal.title).type(13, goal.isActive ? 650 : 500)
                    .foregroundStyle(goal.isActive ? theme.text : theme.text2).frame(height: 16)
                if let status {
                    HStack(spacing: 4) {
                        Text(status).type(12)
                            .foregroundStyle(
                                isUnplanned || goal.isActive && goal.target < life.today ? attention : theme.text2)
                        if life.notable(.goal(goal.id)) != nil {
                            Icon(glyph: .spark, size: 12, filled: true).foregroundStyle(theme.notable)
                        }
                    }.frame(height: 16)
                }
            }
            .lineLimit(1).truncationMode(.tail).padding(.horizontal, 12.5)
            .frame(width: 196, height: height, alignment: .leading)
            .background { box(hue, isActive: goal.isActive, isDry: isUnplanned, isSelected: selected == .goal(goal.id)) }
        }
        .accessibilityValue(isUnplanned ? "Nothing planned" : "")
        .help(goal.title).offset(y: placed.middle - height / 2)
    }

    /// The first Goal when nothing was chosen.
    private func selected(_ plan: AspirationPlan) -> AppStore.Node? {
        store.node ?? plan.goals.first.map { .goal($0.goal.id) }
    }

    /// What was chosen, once the tree has it. What another client added takes a moment.
    private func chosen(_ plan: AspirationPlan) -> AppStore.Node? {
        store.node.flatMap { chosen in
            plan.goals.contains { .goal($0.goal.id) == chosen || $0.children.contains { node($0) == chosen } } ? chosen : nil
        }
    }

    private func node(_ child: AspirationPlan.Child) -> AppStore.Node {
        switch child {
        case .project(let project): .project(project.id)
        case .routine(let routine): .routine(routine.id)
        }
    }

    private func childNode(_ child: AspirationPlan.Child, _ hue: Hue, isActive: Bool, _ selected: AppStore.Node?) -> some View {
        let isProject = if case .project = child { true } else { false }
        return PlainButton("\(isProject ? "Project" : "Routine") \(child.title)") { store.node = node(child) } label: {
            HStack(spacing: 8) {
                Icon(glyph: isProject ? .project : .routine)
                Text(child.title).type(13, isActive ? 650 : 500).lineLimit(1).truncationMode(.tail)
            }
            .foregroundStyle(isActive ? theme.text : theme.text2)
            .padding(.horizontal, 12.5).frame(width: 204, height: 30, alignment: .leading)
            .background { box(hue, isActive: isActive, isSelected: selected == node(child)) }
        }
        .help(child.title)
    }

    private func emptySlot(_ placed: Placed) -> some View {
        MenuButton(name: "Add a Project or Routine to \(placed.branch.goal.title)") {
            store.show(
                .choices([
                    Choice(title: "New Project") { store.dialog = .project(placed.branch.goal, editing: nil) },
                    Choice(title: "New Routine") { store.dialog = .routine(placed.branch.goal, editing: nil) },
                ]), under: $0)
        } label: {
            Text("Add a Project or Routine").type(12.5).foregroundStyle(theme.text3).padding(.horizontal, 12.5)
                .frame(width: 204, height: 30, alignment: .leading)
                .overlay {
                    RoundedRectangle(cornerRadius: 9)
                        .strokeBorder(theme.line, style: StrokeStyle(lineWidth: 1.5, dash: [4.5, 3]))
                }
        }
        .offset(x: 234, y: placed.middle - 15)
    }

    // MARK: Labels on the calendar

    @ViewBuilder private func goalLabel(_ placed: Placed, _ calendar: AspirationCalendar) -> some View {
        let goal = placed.branch.goal
        if goal.isAhead {
            let isLate = goal.target < store.today
            let text = isLate ? late(goal.target, store.today) : goal.target.short(today: store.today)
            let x = calendar.x(max(goal.target, store.today)) + 7, width = Fonts.width(text, 12.5)
            // Left of its tick where the last Project's date is in the way.
            let last: CGFloat? =
                if case .project(let project)? = placed.branch.children.last, !project.isOver {
                    calendar.x(max(project.target, store.today))
                } else { nil }
            // And where the edge is too close to have it on the right.
            let isAtEdge = x + width > calendar.width && !calendar.isBeyond(goal.target)
            let isLeft = isAtEdge || last.map { $0 > x - 8 && $0 < x + width + 6 } ?? false
            Text(text).type(12.5).foregroundStyle(isLate ? attention : theme.text).fixedSize()
                .background(isLeft ? theme.bg : .clear)
                .at(isLeft ? x - 14 - width : min(x, calendar.width - width), placed.y + placed.height - 24, nil, 18)
        }
    }

    @ViewBuilder private func label(
        _ child: AspirationPlan.Child, of goal: Goal, _ life: LifeData, _ calendar: AspirationCalendar, _ y: CGFloat
    ) -> some View {
        let today = calendar.todayX
        switch child {
        case .project(let project):
            if project.isOver {
                Text(project.status.name).type(12.5).foregroundStyle(theme.text3).at(today + 10, y - 9, nil, 18)
            } else {
                let isLate = project.isActive && project.target < life.today
                let end = calendar.x(max(project.target, life.today)), goalX = calendar.x(max(goal.target, life.today))
                let date = project.target.short(today: life.today)
                let width = Fonts.width(date, 12.5)
                // Left of its tick where the Goal's tick, or the edge, is too close.
                let isLeft = (goalX > end && goalX - end < width + 10) || end + 5 + width > calendar.width
                let work = life.work(in: project), rest = work.rest(isShort: true)
                let planned = work.ahead.filter { $0.doDate >= life.today }
                let start = planned.last.map { calendar.x($0.doDate) + 10 } ?? today + 14
                let before = (isLeft ? end - width - 12 : end) - start - 8
                // With no room before the tick, as when it is late, the date follows the next Action.
                let follows = isLate || before < 54 + Fonts.width(rest.more + rest.overdue, 12.5), text = isLate ? late(project.target, life.today) : date
                let x = follows ? min(max(start, end + 8), calendar.width - Fonts.width(text, 12.5) - 144) : start
                HStack(spacing: 0) {
                    if !project.isActive {
                        Text(project.status.name).foregroundStyle(theme.text3).patch(theme.panel)
                    } else if work.isEmpty {
                        HStack(spacing: 8) {
                            Text("No next Action").type(13.5).foregroundStyle(attention)
                            TextButton(title: "Add one", name: "Add an Action to \(project.title)") {
                                store.planAction(for: project)
                            }
                        }.fixedSize().patch(theme.panel)
                    } else if let first = work.next {
                        HStack(spacing: 4) {
                            Text(first.title.text).lineLimit(1).truncationMode(.tail)
                                .foregroundStyle(first.isOverdue(on: life.today) ? attention : theme.text)
                            if !(rest.more + rest.overdue).isEmpty {
                                MenuButton(name: "\(rest.more)\(rest.overdue), show the Actions of \(project.title)") { store.show(.actions(project.id), under: $0) } label: {
                                    RestOfWork(work: work, isShort: true).frame(height: 24).contentShape(.rect)
                                }
                            }
                        }
                        .help(first.title.text).patch(theme.panel)
                    }
                    if follows {
                        Text(text).foregroundStyle(isLate ? attention : theme.text3).fixedSize().patch(theme.panel)
                    }
                }
                .frame(maxWidth: follows ? calendar.width - x : before, alignment: .leading).fixedSize(horizontal: false, vertical: true)
                .type(12.5).at(x, y - 12, nil, 24)
                if !follows {
                    Text(date).type(12.5).foregroundStyle(theme.text3).fixedSize()
                        .background(isLeft ? theme.bg : .clear)
                        .at(isLeft ? end - width - 6 : end + 5, y - 9, nil, 18)
                }
            }
        case .routine(let routine):
            let isLifted = Self.lift(dots(of: routine, life, calendar), calendar) > 0
            RoutineToday(store: store, life: life, routine: routine).patch(theme.panel).at(today + 14, isLifted ? y - 7 : y - 12, nil, 24)
        }
    }

    // MARK: Footer

    private struct Verb { let title: String; let run: () -> Void }

    private func footer(_ life: LifeData, _ aspiration: LifeAspiration, _ plan: AspirationPlan) -> some View {
        HStack(spacing: 20) {
            switch selected(plan) {
            case .goal(let id):
                if let goal = life.alignment.goal(id) {
                    let verbs = goal.changes.map { change in
                        Verb(title: change.verb) {
                            if change.status == .dropped {
                                Task { await store.drop(goal) }
                            } else {
                                save(goal.id.uuid) { (repository, _) async throws(ServerRefusal) in
                                    try await repository.set(change.status, of: goal.id)
                                }
                            }
                        }
                    }
                    // Without one to begin with, that is Add project.
                    let step = life.nextStep(for: goal)
                    let plan = life.isUnplanned(goal) && step != .addProject
                        ? [Verb(title: step.title) { store.plan(goal, by: step) }] : []
                    let edit = Verb(title: "Edit") { store.dialog = .goal(aspiration, editing: goal) }
                    let adds = [
                        Verb(title: "Add project") { store.dialog = .project(goal, editing: nil) },
                        Verb(title: "Add routine") { store.dialog = .routine(goal, editing: nil) },
                    ]
                    details(
                        goal.title, "Goal, \(goal.state(today: life.today)), target \(goal.target.short(today: life.today))",
                        [life.measure(of: goal, in: life.recentTrackers), lastDone(life.lastDone(for: goal), life)],
                        plan + [edit] + verbs + (goal.isActive ? adds : []), id: goal.id.uuid
                    ) { more(.goal(goal.id), goal.title, topicsOf: goal) }
                }
            case .project(let id):
                if let project = life.alignment.projects.first(where: { $0.id == id }) {
                    details(
                        project.title,
                        "Project, \(project.status.name), target \(project.target.short(today: life.today))",
                        [lastDone(life.lastDone(in: project), life)],
                        [
                            Verb(title: "Edit") {
                                guard let goal = life.alignment.goal(project.goal) else { return }
                                store.dialog = .project(goal, editing: project)
                            }
                        ] + project.changes.map { change in
                            Verb(title: change.verb) {
                                if change.status == .dropped {
                                    Task { await store.drop(project) }
                                } else {
                                    save(project.id.uuid) { (repository, _) async throws(ServerRefusal) in
                                        try await repository.set(change.status, of: project.id)
                                    }
                                }
                            }
                        }, id: project.id.uuid
                    ) {
                        MenuButton(name: "Actions of \(project.title)") { store.show(.actions(project.id), under: $0) } label: {
                            Text("Actions").type(12.5, 600).padding(.horizontal, 10).frame(height: 28)
                                .background(theme.raised, in: .rect(cornerRadius: 6))
                        }
                        more(.project(project.id), project.title, topicsOf: nil)
                    }
                }
            case .routine(let id):
                if let routine = life.alignment.routines.first(where: { $0.id == id }) {
                    details(
                        routine.title,
                        [
                            "Routine", routineState(life.state(of: routine)),
                            routine.days.summary,
                        ].joined(separator: ", "),
                        [lastDone(life.lastDone(of: routine), life, named: false), life.timesDone(routine)],
                        [
                            Verb(title: "Edit") {
                                store.dialog = .routine(life.alignment.goal(routine.goal), editing: routine)
                            }
                        ] + routine.changes.map { change in
                            Verb(title: change.verb) { Task { await store.change(routine, by: change) } }
                        }, id: routine.id.uuid
                    ) {}
                }
            case nil: Spacer()
            }
            TextButton(title: "Add a Goal", size: .footer, isPrimary: true) { store.dialog = .goal(aspiration, editing: nil) }
                .disabled(store.isUnreachable).padding(.leading, -14)
        }
        .modifier(FooterBar(height: 58))
    }

    private func save(_ id: UUID, _ work: @escaping AppStore.Work) { Task { await store.change(id, work) } }

    private func routineState(_ state: LifeData.RoutineState) -> String {
        switch state {
        case .waiting, .resting, .starts: state.text.map { $0.prefix(1).lowercased() + $0.dropFirst() } ?? ""
        case .paused, .dropped: state.text ?? ""
        case .notAdded, .added, .done: "Active"
        }
    }

    /// `facts` say how it is going, in a line under the name.
    @ViewBuilder private func details(
        _ title: String, _ state: String, _ facts: [String?], _ verbs: [Verb], id: UUID, @ViewBuilder more: () -> some View
    ) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            HStack(spacing: 20) {
                Text(title).type(13.5, 650).lineLimit(1).truncationMode(.tail).help(title)
                if let failure = store.failure, failure.subject == id {
                    ErrorLine(failure.message)
                } else {
                    Text(state).foregroundStyle(theme.text3).fixedSize()
                }
            }
            .frame(height: 18)
            HStack(spacing: 20) {
                ForEach(facts.compactMap { $0 }, id: \.self) { fact in
                    Text(fact).foregroundStyle(theme.text2).lineLimit(1).truncationMode(.tail).help(fact)
                }
            }
            .frame(height: 18)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        HStack(spacing: 6) {
            if store.saving.contains(id) { Text("Saving…").foregroundStyle(theme.text2) } else {
                ForEach(verbs, id: \.title) { verb in
                    TextButton(title: verb.title, size: .footer, name: "\(verb.title), \(title)", mostWidth: 180, action: verb.run)
                        .help(Fonts.width(verb.title, 12.5, 600) > 180 ? verb.title : "")
                }
            }
            more()
        }
        .fixedSize().disabled(store.isUnreachable)
    }

    /// Topics and the Notable mark, behind one button.
    private func more(_ item: Notable.Item, _ title: String, topicsOf goal: Goal?) -> some View {
        MenuButton(name: "More for \(title)") { frame in
            var choices: [Choice] = []
            if let goal { choices.append(Choice(title: "Topics…") { store.show(.goalTopics(goal.id), under: frame) }) }
            if let notable = store.life?.notable(item) {
                choices.append(
                    Choice(title: "Edit note…") { store.dialog = .notable(item, title: title, existing: notable) })
                choices.append(Choice(title: "Unmark notable") { Task { await store.unmark(notable) } })
            } else {
                choices.append(
                    Choice(title: "Mark notable…") { store.dialog = .notable(item, title: title, existing: nil) })
            }
            store.show(.choices(choices), under: frame)
        } label: {
            Icon(glyph: .dots, size: 16).frame(width: 28, height: 28).background(theme.raised, in: .rect(cornerRadius: 6))
        }
    }
}

/// "Last done Tue 26 Jan, Open a savings account"
@MainActor private func lastDone(_ action: Action?, _ life: LifeData, named: Bool = true) -> String {
    guard let action, let day = action.completedOn else { return "Nothing done yet" }
    let when = day == life.today ? "today" : "\(day.weekdayShort) \(day.short(today: life.today))"
    return "Last done \(when)\(named ? ", \(action.title.text)" : "")"
}

/// What a Routine does today, or the button that adds it.
private struct RoutineToday: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let life: LifeData
    let routine: Routine
    var body: some View {
        let state = life.state(of: routine)
        Group {
            if let text = state.text {
                if state == .added || state == .done {
                    HStack(spacing: 6) {
                        Icon(glyph: .check)
                        Text(text)
                    }.type(13.5).foregroundStyle(theme.done)
                } else {
                    Text(text).foregroundStyle(theme.text3)
                }
            } else {
                TextButton(title: "Add today", name: "Add \(routine.title) today") {
                    Task {
                        await store.change(routine.id.uuid) { (repository, today) async throws(ServerRefusal) in
                            try await repository.addToday(routine.id, today: today)
                        }
                    }
                }.disabled(store.isUnreachable || store.saving.contains(routine.id.uuid))
            }
        }
        .type(12.5).fixedSize()
    }
}

/// Puts a Life Aspiration away, or takes it up again.
private struct ActivityButton: View {
    let store: AppStore
    let aspiration: LifeAspiration
    let size: TextButton.Size
    var body: some View {
        HStack(spacing: 12) {
            TextButton(
                title: aspiration.change.verb, size: size, isPrimary: size == .page && !aspiration.isActive,
                name: "\(aspiration.change.verb), \(aspiration.title)"
            ) { Task { await store.changeActivity(of: aspiration) } }
            .disabled(store.isUnreachable || store.saving.contains(aspiration.id.uuid))
            if let failure = store.failure, failure.subject == aspiration.id.uuid { ErrorLine(failure.message) }
        }
    }
}
