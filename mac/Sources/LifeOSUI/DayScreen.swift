import LifeOSDomain
import SwiftUI

/// Day: what do I do now, and what is it for? `docs/design.md` section 9.1.
struct DayScreen: View {
    @Environment(\.theme) private var theme
    @Bindable var store: AppStore

    var body: some View {
        VStack(spacing: 0) {
            DayHeader(store: store)
            if let snapshot = store.snapshot, let plan = store.plan {
                Group {
                    if plan.sections.isEmpty && (store.isZen || plan.cards.isEmpty && plan.withoutGoal.isEmpty) {
                        empty
                    } else {
                        content(snapshot, plan)
                    }
                }
                .overlay(alignment: .bottomTrailing) {
                    VStack(alignment: .trailing, spacing: 0) {
                        // The End of day panel covers this corner, and has the notice in it.
                        if !store.isEndOfDayOpen {
                            if let notice = store.notice { NoticeBar(store: store, notice: notice) }
                            let several = store.severalSelected
                            if !several.isEmpty { SelectionBar(store: store, actions: several) }
                        }
                    }
                }
                if !store.isZen { DayFooter(store: store, snapshot: snapshot) }
            } else {
                Unloaded(store: store, what: store.day == store.today ? "today’s Actions" : "this day’s Actions") { skeleton }
            }
        }
    }

    private var emptyTitle: String { "Nothing planned for \(store.day == store.today ? "today" : "this day")" }

    private var empty: some View {
        EmptyScreen(
            title: emptyTitle,
            text: store.day < store.today
                ? "No Action was due or done." : "Add the first Action above, or bring one in from a Goal."
        ) { TextButton(title: "Open the Alignment Zone", size: .page) { store.open(.alignment) } }
    }

    /// Shapes where the rows and cards will be.
    private var skeleton: some View {
        HStack(alignment: .top, spacing: DayLayout.curveGap(1152)) {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(Array([0.62, 0.48, 0.55, 0, 0.4, 0.58, 0.51, 0.44, 0.6].enumerated()), id: \.offset) { _, share in
                    HStack(spacing: 12) {
                        if share > 0 {
                            RoundedRectangle(cornerRadius: 4).fill(theme.raised).frame(width: 16, height: 16)
                            RoundedRectangle(cornerRadius: 4).fill(theme.raised).frame(width: 610 * share, height: 10)
                        }
                    }.padding(.leading, 8).frame(height: DayLayout.rowHeight)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            VStack(spacing: 10) {
                ForEach(0..<4, id: \.self) { _ in RoundedRectangle(cornerRadius: 10).fill(theme.panel).frame(height: 78) }
            }.frame(width: DayLayout.cardWidth)
        }
        .padding(.horizontal, 24).padding(.top, 14).frame(maxHeight: .infinity, alignment: .top)
    }

    private func content(_ snapshot: DaySnapshot, _ plan: DayPlan) -> some View {
        GeometryReader { window in
            let width = window.size.width - 48
            ScrollViewReader { reader in
                ScrollView(.vertical) {
                    ZStack(alignment: .topLeading) {
                        if !store.isZen { CurveLayer(store: store, snapshot: snapshot, plan: plan, width: width) }
                        HStack(alignment: .top, spacing: DayLayout.curveGap(width)) {
                            list(snapshot, plan).frame(maxWidth: store.isZen ? DayLayout.listWidth : .infinity)
                            if !store.isZen { cards(plan, snapshot.life) }
                        }
                    }
                    // Without the cards, the last rows can still be scrolled clear of the notice.
                    .padding(.bottom, store.isZen ? 52 : 0)
                    .frame(width: width, alignment: store.isZen ? .top : .topLeading)
                    .frame(minHeight: window.size.height, alignment: .top)
                    .padding(.horizontal, 24)
                }
                .scrollIndicators(.never)
                // The arrow keys and a search can select a row that is out of sight.
                .onChange(of: store.selection, initial: true) { _, selection in if let selection { reader.scrollTo(Line.ID.action(selection)) } }
                // A row out of sight is not there to open its menu.
                .onChange(of: store.keyRequest) { _, request in
                    if case .actionMenu(let id) = request { reader.scrollTo(Line.ID.action(id)) }
                }
            }
        }
    }

    private func list(_ snapshot: DaySnapshot, _ plan: DayPlan) -> some View {
        LazyVStack(alignment: .leading, spacing: 0) {
            if plan.sections.isEmpty {
                VStack(alignment: .leading, spacing: 4) {
                    Text(emptyTitle).type(15, 650)
                    Text(
                        store.day < store.today
                            ? "No Action was due or done." : "Add the first Action above, or start from a Goal at the right."
                    ).foregroundStyle(theme.text2)
                }
                .padding(8)
            }
            // One flat list. In one per section, a lazy stack shows an Action that changes section as it was before.
            ForEach(plan.sections.flatMap { [Line.heading($0)] + $0.actions.map(Line.action) }) { line in
                switch line {
                case .heading(let section): heading(section)
                case .action(let action): ActionRow(store: store, snapshot: snapshot, action: action)
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .background { ListStop(store: store) }
    }

    private enum Line: Identifiable {
        case heading(DayPlan.Section), action(Action)
        enum ID: Hashable { case heading(DayPlan.Section.Kind), action(RecordID<Action>) }
        var id: ID {
            switch self {
            case .heading(let section): .heading(section.kind)
            case .action(let action): .action(action.id)
            }
        }
    }

    private func heading(_ section: DayPlan.Section) -> some View {
        HStack(alignment: .bottom, spacing: 14) {
            HStack(spacing: 8) {
                if case .success = section.kind {
                    Icon(glyph: .star, filled: true).foregroundStyle(theme.star).offset(y: 2.25)
                }
                Text(section.title).type(13.5, 650)
                Text(section.count).type(13.5).foregroundStyle(theme.text3)
            }
            .frame(height: 18).padding(.leading, 8).padding(.bottom, 4)
            .accessibilityElement(children: .combine)
            if section.kind == .backlog, section.actions.count > 1 {
                Placed { frame in
                    TextButton(title: "Move all…", name: "Move all in the Backlog") { store.show(.move(section.actions.map(\.id)), under: frame()) }
                }
                .disabled(store.isUnreachable)
            }
        }
        .frame(height: DayLayout.rowHeight, alignment: .bottom)
    }

    private func cards(_ plan: DayPlan, _ life: LifeData) -> some View {
        let alignment = life.alignment
        let selected = store.selection.flatMap { id in plan.actions.first { $0.id == id } }
        let hot = selected.flatMap { store.snapshot?.alignment.goal(servedBy: $0)?.id }
        return VStack(spacing: DayLayout.cardSpacing) {
            ForEach(plan.cards) { card in
                let hasButton = card.isDry && store.day >= store.today
                PlainButton(
                    [
                        card.goal.title, card.aspiration.title, card.status, "\(abs(card.daysToTarget)) \(card.daysText)",
                        card.due?.text, card.measure,
                    ].compactMap { $0 }.joined(separator: ", ")
                ) { store.open(card.goal) } label: {
                    GoalCardView(card: card, isHot: card.id == hot, openDay: store.day, hasButton: hasButton)
                }
                .accessibilityValue(card.weekText)
                // Beside the card's own button, because a button inside another cannot be pressed.
                .overlay(alignment: .topLeading) {
                    if hasButton {
                        GoalPlanner(store: store, life: life, goal: card.goal, isShort: true)
                            .frame(width: GoalCardView.textWidth, alignment: .trailing)
                            .offset(x: GoalCardView.margin, y: 9)
                    }
                }
            }
            ForEach(plan.withoutGoal) { aspiration in
                GoalCardBox(
                    small: aspiration.title, title: "", status: alignment.missingGoal(of: aspiration.id, today: store.today), hue: nil, isDry: true
                ) { GoalStarter(store: store, alignment: alignment, aspiration: aspiration) }
                .frame(height: DayLayout.shortCardHeight)
            }
        }
        .padding(.top, DayLayout.cardsTop)
        .frame(width: DayLayout.cardWidth)
    }
}

/// The curves from the Actions to their Goals. Those of the rows out of sight are left out.
private struct CurveLayer: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let snapshot: DaySnapshot
    let plan: DayPlan
    let width: CGFloat

    var body: some View {
        // In whole rows, so that this draws again for each row and not for each point.
        Local(0...0) { $rows in
            Canvas { context, _ in
                let layout = DayLayout(
                    plan: plan, alignment: snapshot.alignment, entry: snapshot.entry, selection: store.selection, width: width)
                for curve in layout.curves where rows.contains(DayLayout.row(at: curve.start.y)) {
                    let middle = (curve.start.x + curve.end.x) / 2
                    var path = Path()
                    path.move(to: curve.start)
                    path.addCurve(
                        to: curve.end, control1: CGPoint(x: middle, y: curve.start.y),
                        control2: CGPoint(x: middle, y: curve.end.y))
                    context.stroke(path, with: .color(theme.hue(curve.hue).opacity(curve.opacity)), lineWidth: curve.width)
                }
            }
            .accessibilityHidden(true)
            .onGeometryChange(for: ClosedRange<Int>.self) { space in
                guard let seen = space.bounds(of: .scrollView(axis: .vertical)) else { return 0...0 }
                return DayLayout.row(at: seen.minY)...DayLayout.row(at: seen.maxY)
            } action: { rows = $0 }
        }
    }
}

/// Where something went, with a way back.
struct NoticeBar: View {
    let store: AppStore
    let notice: AppStore.Notice
    var body: some View {
        // A title in it can be long, and what was done comes after it.
        NoticeLine(store: store, notice: notice).lineLimit(1).truncationMode(.middle)
            .modifier(FloatingBar(endsInButton: notice.canUndo))
    }
}

extension View {
    /// Has the notice at its bottom right, while there is one.
    func showsNotice(of store: AppStore) -> some View {
        overlay(alignment: .bottomTrailing) { if let notice = store.notice { NoticeBar(store: store, notice: notice) } }
    }
}

struct NoticeLine: View {
    let store: AppStore
    let notice: AppStore.Notice
    var body: some View {
        HStack(spacing: 12) {
            Text(notice.text).help(notice.text)
            if let interaction = notice.toLog {
                TextButton(title: "Log interaction") { store.log(interaction) }
            }
            if notice.canUndo {
                TextButton(title: "Undo ⌘Z", name: "Undo") { Task { await store.undo() } }.disabled(store.isUnreachable)
            }
        }
    }
}

/// Above the footer at the right. In Day it is over the cards, so that it covers no Action.
private struct FloatingBar: ViewModifier {
    @Environment(\.theme) private var theme
    let endsInButton: Bool
    func body(content: Content) -> some View {
        content.padding(.leading, 14).padding(.trailing, endsInButton ? 8 : 14).frame(height: 38)
            .background(theme.panel, in: .rect(cornerRadius: 10))
            .overlay { RoundedRectangle(cornerRadius: 10).strokeBorder(theme.text3, lineWidth: 1) }
            .padding(.trailing, 24).padding(.bottom, 14)
    }
}

/// What can be done with several selected Actions at once.
private struct SelectionBar: View {
    let store: AppStore
    let actions: [Action]

    var body: some View {
        let ids = actions.map(\.id), day = min(store.day, store.today)
        let done = count(ids, .complete(on: day)), open = count(ids, .drop(on: store.today))
        HStack(spacing: 8) {
            Text("\(actions.count) selected").padding(.trailing, 4)
                .onChange(of: actions.count, initial: true) { _, count in
                    AccessibilityNotification.Announcement("\(count) selected").post()
                }
            if store.canPlanSelected {
                Placed { frame in
                    let move = { if open > 0 { store.show(.move(ids), under: frame()) } }
                    TextButton(title: "Move\(part(open)) to…", name: name("Move", open)) {
                        move()
                        store.didByHand(.move)
                    }
                        .answers(.moveSelected, of: store, move)
                }
                .help("Return").disabled(open == 0)
            }
            TextButton(title: "Complete\(part(done))", name: name("Complete", done)) {
                Task { await store.completeSelected() }
                store.didByHand(.complete)
            }
                .help("Space").disabled(done == 0)
            if store.canPlanSelected {
                TextButton(title: "Drop\(part(open))", name: name("Drop", open)) {
                    Task { await store.dropSelected() }
                    store.didByHand(.drop)
                }
                    .help("Delete").disabled(open == 0)
            }
        }
        .modifier(FloatingBar(endsInButton: true))
        .disabled(store.isUnreachable)
    }

    private func count(_ ids: [RecordID<Action>], _ change: SharedChange) -> Int { store.life?.split(ids, by: change).go.count ?? 0 }
    /// Says how many of them it is for, when it is not for all.
    private func part(_ count: Int) -> String { count == actions.count ? "" : " \(count)" }
    private func name(_ verb: String, _ count: Int) -> String { "\(verb) \(count) selected Action\(count == 1 ? "" : "s")" }
}

// MARK: Header

private struct DayHeader: View {
    @Environment(\.theme) private var theme
    @FocusState private var isTyping: Bool
    @Bindable var store: AppStore

    var body: some View {
        HStack(spacing: 8) {
            IconButton(name: "Day before", glyph: .left) { store.open(store.day.adding(-1)) }
            GoToButton(store: store, title: store.day.long(today: store.today), size: 20).fixedSize()
            IconButton(name: "Day after", glyph: .right) { store.open(store.day.adding(1)) }
            if store.day == store.today {
                IconButton(name: "Guiding Principles", glyph: .compass) { store.go(.principles(isFromDay: true)) }
                    .help("Guiding Principles")
            } else {
                TextButton(title: "Back to today") { store.open(store.today) }
            }
            if store.day < store.today { Spacer(minLength: 0) } else { newAction.padding(.leading, 14) }
            if let failure = store.failure, failure.subject == nil, store.dialog == nil {
                Text(failure.message).type(13.5).foregroundStyle(theme.error).lineLimit(1).layoutPriority(1).help(failure.message)
            }
            HStack {
                if let plan = store.plan, let alignment = store.snapshot?.alignment {
                    let serving = plan.counted.count { alignment.goal(servedBy: $0) != nil }
                    if !plan.counted.isEmpty {
                        Text("\(serving) of \(plan.counted.count) serve a Goal").type(13.5)
                            .foregroundStyle(theme.text2).fixedSize()
                    }
                }
            }
            // Holds its place while a day loads, so that New Action keeps its width.
            .frame(minWidth: 146, alignment: .trailing)
        }
        .padding(.horizontal, 24)
        .frame(height: 53)
        .overlay(alignment: .top) { theme.line.frame(height: 1).offset(y: -1) }
        .padding(.top, 1)
    }

    private var newAction: some View {
        let alignment = store.snapshot?.alignment
        return HStack(spacing: 11) {
            Icon(glyph: .plus).foregroundStyle(theme.text3)
            PlainField(name: "New Action", text: $store.draftTitle, prompt: "New Action").type(13.5)
                .focused($isTyping)
                .onSubmit { Task { await store.addAction() } }
            whenRead
            if let bit = store.life?.neuroBits.first(where: { $0.id == store.draftNeuroBit }) {
                draftTag(bit.title, bit.kind.glyph, "The Action is for \(bit.title). Click to leave that out.") {
                    store.draftNeuroBit = nil
                }
            }
            if let person = store.life?.people.first(where: { $0.id == store.draftPerson }) {
                draftTag(person.name, .person, "The Action is about \(person.name). Click to leave that out.") {
                    store.draftPerson = nil
                }
            }
            InlineSelect(
                store: store, name: "Priority", chosen: store.draftPriority.name,
                choices: Priority.allCases.map { priority in
                    Choice(title: priority.name, isOn: priority == store.draftPriority) { store.draftPriority = priority }
                })
            InlineSelect(
                store: store, name: "Project",
                chosen: alignment?.projects.first { $0.id == store.draftProject && $0.isActive }?.title ?? "No project",
                choices: alignment.map { Choice.projects(store, $0, chosen: store.draftProject) { store.linkNewAction(to: $0) } } ?? [])
        }
        .padding(.horizontal, 12).frame(minWidth: 200, maxWidth: .infinity).frame(height: 36)
        .modifier(FieldBox(isFocused: isTyping, isInvalid: store.isRefused(.newAction)))
        .answers(.newAction, of: store) { isTyping = true }
        .onChange(of: isTyping) { if isTyping { store.didClickInto(.newAction) } }
        .disabled(store.isUnreachable)
    }

    /// The day, the time, and the deadline that adding would take out of the title, or the Routine that it asks for.
    @ViewBuilder private var whenRead: some View {
        let written = store.writtenAction, today = store.today
        if let routine = written.routine {
            draftTag(
                "Make it a Routine", .routine, "Opens New Routine with “\(routine.title)”, \(routine.days.summary). Return adds one Action.",
                name: "Make it a Routine", hasCross: false
            ) { store.makeRoutine(routine) }
        }
        let name = { (day: Day) in "\(day.weekdayShort) \(day.short(today: today))" }
        let day = written.day.map { $0 == today ? "Today" : name($0) }
        let parts = [day, written.time?.text, written.deadline.map { "by \(name($0))" }].compactMap { $0 }
        if !parts.isEmpty {
            let when = parts.joined(separator: ", ")
            let meaning = written.deadline == nil ? "for \(when)" : "\(when), which is its deadline"
            draftTag(
                when, .clock, "It is added as “\(written.title)”, \(meaning). Click to keep the words in the title.", maxWidth: 280,
                name: "\(when), keep it in the title"
            ) { store.keepTitle() }
        }
    }

    /// Something that the new Action will have, with an × to leave it out, or that it could be.
    private func draftTag(
        _ title: String, _ glyph: Icon.Glyph, _ help: String, maxWidth: CGFloat = 190, name: String? = nil,
        hasCross: Bool = true, action: @escaping () -> Void
    ) -> some View {
        PlainButton(name ?? "Leave out \(title)", action: action) {
            HStack(spacing: 6) {
                Icon(glyph: glyph)
                Text(title).type(12.5, 550).lineLimit(1).truncationMode(.tail)
                if hasCross { Icon(glyph: .close, size: 11).foregroundStyle(theme.text2) }
            }
            .padding(.horizontal, 8).frame(maxWidth: maxWidth).frame(height: 24)
            .background(theme.panel, in: .rect(cornerRadius: 5))
        }
        .fixedSize().help(help)
    }
}

// MARK: Rows

private struct ActionRow: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let snapshot: DaySnapshot
    let action: Action

    private var isSelected: Bool { store.isSelected(action) }
    /// By the end of the open day.
    private var isDone: Bool { action.isDone(by: snapshot.day) }
    private var goal: Goal? { snapshot.alignment.goal(servedBy: action) }

    var body: some View {
        Hovering { hovering in
            HStack(spacing: 11) {
                if action.isDropped {
                    Icon(glyph: .close, size: 12).foregroundStyle(theme.text3).frame(width: 16, height: 16)
                } else {
                    Checkbox(
                        name: "Complete \(action.title.text)", isOn: isDone,
                        isSaving: store.saving.contains(action.id.uuid)
                    ) {
                        Task { await store.toggleDone(action) }
                        store.didByHand(.complete)
                    }
                    .disabled(store.isUnreachable || action.isExpected).opacity(action.isExpected ? 0.45 : 1)
                }
                star
                title
                if let failure = store.failure, failure.subject == action.id.uuid {
                    // In the row, because the next one starts right under it.
                    Text(failure.message).type(12.5).foregroundStyle(theme.error)
                        .lineLimit(1).truncationMode(.tail).layoutPriority(1).help(failure.message)
                }
                if !action.note.isEmpty { noteMark }
                if let bit = snapshot.life.neuroBit(of: action) { mark(bit.title, bit.kind.glyph) { store.open(bit.id) } }
                if let person = snapshot.life.person(of: action) { mark(person.name, .person) { store.open(person.id) } }
                if let since = action.waitingSince { wait(since) }
                if let time = action.time {
                    Text(time.text).type(13.5).monospacedDigit().foregroundStyle(theme.text2).fixedSize()
                }
                if let call = action.deadlineCall(on: store.today) { deadline(call) }
                if snapshot.day == store.today, action.isOverdue(on: store.today) {
                    Text(action.doDate.short).type(13.5).foregroundStyle(theme.attention)
                }
                if let sequel {
                    Text(sequel).type(12.5).foregroundStyle(theme.text3).fixedSize()
                }
                if action.isDropped {
                    TextButton(title: "Restore", name: "Restore \(action.title.text)") {
                        Task { await store.toggleDone(action) }
                    }
                    .disabled(store.isUnreachable || store.saving.contains(action.id.uuid))
                }
                if store.hasMenu(action), hovering || isSelected && store.selected?.isSeveral == false { menu }
                trailing
                Circle().fill(theme.hue(goal.flatMap { snapshot.alignment.hue(of: $0.aspiration) }))
                    .frame(width: 10, height: 10)
            }
            .padding(.leading, 8)
            .frame(height: DayLayout.rowHeight)
            .background(
                isSelected ? theme.raised : hovering ? theme.panel : .clear, in: .rect(cornerRadius: 6))
        }
    }

    /// Opens what the Action names.
    private func mark(_ title: String, _ glyph: Icon.Glyph, open: @escaping () -> Void) -> some View {
        PlainButton("Open \(title)", action: open) {
            Icon(glyph: glyph, size: 15).foregroundStyle(theme.text2).frame(width: 18, height: 22)
        }.help(title)
    }

    private func deadlineText(_ call: Action.DeadlineCall) -> String {
        switch call {
        case .due(let day): day == store.today ? "Due today" : "Due \(day.short(today: store.today))"
        case .missed(let day): "Was due \(day.short(today: store.today))"
        }
    }
    /// It starts with "Due", because the overdue Do Date beside it is a day too.
    private func deadline(_ call: Action.DeadlineCall) -> some View {
        let isMissed = if case .missed = call { true } else { false }
        return Text(deadlineText(call)).type(12.5, 600).foregroundStyle(isMissed ? theme.error : theme.attention).fixedSize()
            .accessibilityHidden(true)
    }

    private func wait(_ since: Day) -> some View {
        let since = "since \(since.short(today: store.today))"
        return HStack(spacing: 4) {
            Icon(glyph: .hourglass)
            Text(since).type(12.5).fixedSize()
        }
        .foregroundStyle(theme.text2)
        .help("Waiting \(snapshot.life.wait(of: action) ?? since)")
        .accessibilityHidden(true)
    }

    private var title: some View {
        Button { store.click(action.id, NSApp.currentEvent?.modifierFlags ?? []) } label: {
            let isOver = isDone || action.isDropped
            Text(action.title.text).type(13.5, isOver ? 400 : 500)
                .strikethrough(isDone)
                .foregroundStyle(isOver ? theme.text3 : theme.text)
                .lineLimit(1).truncationMode(.tail)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help(action.title.text)
        .accessibilityLabel(
            [action.title.text, action.time.map { "at \($0.text)" }, action.priority.name, goal.map { "serves \($0.title)" },
             snapshot.life.person(of: action).map { "about \($0.name)" },
             action.waitingSince.map { "waiting since \($0.short(today: store.today))" },
             action.deadlineCall(on: store.today).map { deadlineText($0) },
             action.note.isEmpty ? nil : "has a note",
             action.isDropped ? "dropped" : nil, action.isDropped ? nil : sequel?.lowercased()]
                .compactMap { $0 }.joined(separator: ", "))
        .accessibilityAddTraits(isSelected ? .isSelected : [])
        .accessibilityAction(named: isSelected ? "Take out of the selection" : "Select too") { store.toggleSelection(of: action.id) }
    }

    /// What became of it after this day, such as "Moved to 29 Jan".
    private var sequel: String? {
        switch action.sequel(after: snapshot.day) {
        case .done(let day): "Done \(day.short(today: store.today))"
        case .dropped(let day): "Dropped \(day.short(today: store.today))"
        case .moved(let day): "Moved to \(day.short(today: store.today))"
        case nil: nil
        }
    }

    @ViewBuilder private var star: some View {
        let title = action.title.text
        switch snapshot.star(of: action) {
        case .free(let isOn): starButton("Star \(title)", isOn ? "on" : "off", isOn ? theme.star : theme.text3, filled: isOn)
        case .comesToday(let wasSuccess):
            starButton("Star \(title) for today", wasSuccess ? "was a success Action" : "off", wasSuccess ? theme.star : theme.text3)
                .help(
                    wasSuccess
                        ? "A success Action of \(action.doDate.short(today: store.today)). Star it for today."
                        : "Star it, and it comes to today.")
        case .ofAnotherDay:
            starButton("Star \(title)", "not on this day", theme.text3).opacity(0.4).help(store.ofAnotherDay(action))
        case .was:
            Icon(glyph: .star, size: 15, filled: true).foregroundStyle(theme.star).frame(width: 16)
                .accessibilityElement().accessibilityLabel("\(title) was a success Action")
        case .none where action.isExpected:
            Icon(glyph: .routine, size: 15).foregroundStyle(theme.text3).frame(width: 16)
                .help("This Routine comes on the list when the day begins.").accessibilityHidden(true)
        case .none: Color.clear.frame(width: 16, height: 16)
        }
    }
    private func starButton(_ name: String, _ value: String, _ color: Color, filled: Bool = false) -> some View {
        Button { Task { await store.toggleStar(action) } } label: {
            Icon(glyph: .star, size: 15, filled: filled).foregroundStyle(color).frame(width: 16).contentShape(.rect)
        }
        .buttonStyle(AsDrawn()).disabled(store.isUnreachable).accessibilityLabel(name).accessibilityValue(value)
    }

    private func openMenu(under frame: CGRect) {
        store.selection = action.id
        store.show(.action(action.id), under: frame)
    }

    /// Its tooltip is the note. A click opens the menu, which has all of it.
    @ViewBuilder private var noteMark: some View {
        let mark = Icon(glyph: .text, size: 15).foregroundStyle(theme.text2).frame(width: 18, height: 22)
        if store.hasMenu(action) {
            Placed { frame in
                PlainButton("Note of \(action.title.text)", action: { openMenu(under: frame()) }) { mark }
            }
            .help(action.note)
        } else {
            mark.help(action.note).accessibilityElement().accessibilityLabel("Note: \(action.note)")
        }
    }

    private var menu: some View {
        Placed { frame in
            let open = { openMenu(under: frame()) }
            PlainButton("More for \(action.title.text)") {
                open()
                store.didByHand(.openMenu)
            } label: {
                Icon(glyph: .dots, size: 16).foregroundStyle(theme.text)
                    .frame(width: 24, height: 22).background(theme.panel, in: .rect(cornerRadius: 5))
            }
            .answers(.actionMenu(action.id), of: store, open)
        }
    }

    private var trailing: some View {
        Group {
            if store.saving.contains(action.id.uuid) {
                Text("Saving…").type(12.5).foregroundStyle(theme.text2)
            } else {
                Text(action.priority.name).type(12.5, 600).foregroundStyle(
                    action.priority == .urgent
                        ? theme.error : action.priority == .scheduled ? theme.attention : theme.text2)
            }
        }
        .frame(width: 66, alignment: .trailing)
    }
}

// MARK: Goal cards

private struct GoalCardView: View {
    @Environment(\.theme) private var theme
    let card: DayPlan.GoalCard
    let isHot: Bool
    let openDay: Day
    let hasButton: Bool
    static let margin: CGFloat = 15.5
    private static let square: CGFloat = 14, gap: CGFloat = 3
    /// What the squares leave.
    static let textWidth: CGFloat = DayLayout.cardWidth - 2 * margin - 12 - (7 * square + 6 * gap)

    var body: some View {
        GoalCardBox(
            small: card.aspiration.title, title: card.goal.title, status: card.status, hue: card.hue, isHot: isHot,
            isDry: card.isDry, due: card.due, measure: card.measure, room: hasButton ? 78 : 0
        ) {
            VStack(alignment: .trailing, spacing: 4) {
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    Text("\(abs(card.daysToTarget))").type(20, 700)
                    Text(card.daysText).type(12).foregroundStyle(card.isLate ? theme.attention : theme.text2)
                }.fixedSize().frame(height: 24)
                HStack(spacing: Self.gap) {
                    ForEach(card.squares.indices, id: \.self) { index in
                        let isOpenDay = index == openDay.weekday
                        VStack(spacing: 4) {
                            Text(Weekdays.names[index].prefix(1)).type(12, isOpenDay ? 700 : 400)
                                .foregroundStyle(isOpenDay ? theme.text : theme.text2).fixedSize().frame(width: Self.square, height: 11)
                            square(card.squares[index]).frame(width: Self.square, height: Self.square)
                                .overlay {
                                    if isOpenDay {
                                        RoundedRectangle(cornerRadius: 5.5).strokeBorder(theme.text, lineWidth: 1.5).padding(-2.5)
                                    }
                                }
                        }
                    }
                }
                .help(card.weekText)
            }
        }
        .frame(width: DayLayout.cardWidth, height: DayLayout.height(of: card))
    }

    /// Each kind has a shape of its own, so that none is told by its color alone.
    @ViewBuilder private func square(_ square: DayPlan.Square) -> some View {
        switch square {
        case .empty: RoundedRectangle(cornerRadius: 3).strokeBorder(theme.text3, lineWidth: 1)
        // As a planned Action looks on a calendar.
        case .planned: Circle().strokeBorder(theme.hue(card.hue), lineWidth: 2.5).padding(1)
        case .done(let count):
            RoundedRectangle(cornerRadius: 3).fill(theme.hue(card.hue))
                .overlay { Text(count > 9 ? "9+" : "\(count)").type(12, 700).foregroundStyle(theme.onHue).fixedSize() }
        }
    }
}

// MARK: Footer

private struct DayFooter: View {
    @Environment(\.theme) private var theme
    @Bindable var store: AppStore
    let snapshot: DaySnapshot

    var body: some View {
        // Three when there are more than four, then the rest in the panel.
        let trackers = snapshot.life.activeTrackers, shown = trackers.prefix(trackers.count > 4 ? 3 : 4)
        HStack(spacing: 20) {
            if store.day > store.today {
                Text("Trackers open on the day.").foregroundStyle(theme.text3)
                Spacer()
            } else {
                PlainButton("End of day") { store.isEndOfDayOpen.toggle() } label: {
                    HStack(spacing: 4) {
                        Text("End of day").type(13.5, 650)
                        Icon(glyph: store.isEndOfDayOpen ? .down : .up)
                    }.foregroundStyle(theme.text).fixedSize().frame(height: 28)
                }
                if !store.isEndOfDayOpen {
                    ForEach(shown) { tracker in
                        HStack(spacing: 8) {
                            Text(tracker.name).fixedSize()
                            TrackerInput(store: store, snapshot: snapshot, tracker: tracker)
                        }
                    }
                    if trackers.count > shown.count {
                        PlainButton { store.isEndOfDayOpen = true } label: { Text("\(trackers.count - shown.count) more").fixedSize() }
                    }
                    Field(
                        name: "Reflection", text: $store.reflection, prompt: store.reflectionQuestion, height: 32,
                        status: store.textStatus, leave: store.saveOpenText)
                }
            }
        }
        .type(13.5).foregroundStyle(theme.text2)
        .modifier(FooterBar(height: 58))
        // Closing the panel needs no server.
        .disabled(store.isUnreachable && !store.isEndOfDayOpen)
    }
}

/// "7.4 h", "4 of 5", or "Yes"
func text(of value: TrackedValue?, _ tracker: Tracker) -> String? {
    switch (value, tracker.kind) {
    case (.number(let n), .number(let unit, _)): "\(n) \(unit)"
    case (.number(let n), _): n
    case (.scale(let n), _): "\(n) of 5"
    case (.yesNo(let yes), _): yes ? "Yes" : "No"
    case (nil, _): nil
    }
}

struct TrackerInput: View {
    @Environment(\.theme) private var theme
    @Bindable var store: AppStore
    let snapshot: DaySnapshot
    let tracker: Tracker
    /// The End of day panel has more room.
    var isLarge = false

    var body: some View {
        switch tracker.kind {
        case .number(let unit, let decimals):
            let error = store.numberError(for: tracker), usual = store.usualNumber(for: tracker)
            HStack(spacing: isLarge ? 6 : 5) {
                NumberField(
                    name: tracker.name,
                    text: Binding(
                        get: { store.numberText(for: tracker) },
                        set: { store.typeNumber($0, for: tracker) }),
                    prompt: decimals == 0 ? "0" : "0." + String(repeating: "0", count: decimals),
                    isInvalid: error != nil, isLarge: isLarge
                , save: store.saveOpenText)
                Text(error ?? usual.map { "Usually about \($0)" } ?? unit).type(error == nil && usual == nil ? 13.5 : 12.5)
                    .foregroundStyle(error != nil ? theme.error : usual != nil ? theme.attention : theme.text2).fixedSize()
                    .frame(minWidth: isLarge ? 46 : nil, alignment: .leading)
            }
        case .scale:
            let point = if case .scale(let point) = snapshot.values[tracker.id] { point } else { 0 }
            HStack(spacing: isLarge ? 5 : 4) {
                ForEach(1...5, id: \.self) { n in
                    PlainButton("\(tracker.name) \(n)") {
                        Task { await store.record(.scale(n), for: tracker) }
                    } label: {
                        Dot(isOn: n <= point, size: isLarge ? 17 : 15)
                    }
                    .accessibilityAddTraits(n == point ? .isSelected : [])
                }
                if isLarge, let words = text(of: snapshot.values[tracker.id], tracker) {
                    Text(words).foregroundStyle(theme.text2).padding(.leading, 3)
                }
            }
        case .yesNo:
            let answer: Bool? = if case .yesNo(let yes) = snapshot.values[tracker.id] { yes } else { nil }
            SegmentedControl(
                segments: [(true, "Yes"), (false, "No")], chosen: answer, size: .small, name: tracker.name
            ) { yes in Task { await store.record(.yesNo(yes), for: tracker) } }
        }
    }
}

/// A right-aligned number that saves on Return and on leaving the field.
private struct NumberField: View {
    @Environment(\.theme) private var theme
    @FocusState private var isFocused: Bool
    let name: String
    @Binding var text: String
    let prompt: String
    let isInvalid, isLarge: Bool
    let save: () -> Void
    var body: some View {
        let shape = RoundedRectangle(cornerRadius: isLarge ? 6 : 5)
        PlainField(name: name, text: $text, prompt: prompt, alignment: .trailing)
            .focused($isFocused).onSubmit(save)
            .onChange(of: isFocused) { if !isFocused { save() } }
            .padding(.horizontal, 7).frame(width: isLarge ? 54 : 46, height: isLarge ? 28 : 26)
            .background(theme.raised, in: shape)
            .overlay {
                if isInvalid { shape.strokeBorder(theme.error, lineWidth: 1.5) } else if isFocused {
                    RoundedRectangle(cornerRadius: 8).strokeBorder(theme.accent, lineWidth: 2).padding(-3)
                }
            }
    }
}

/// All Trackers and a longer reflection. `docs/design.md` section 9.1.
struct EndOfDayPanel: View {
    @Environment(\.theme) private var theme
    @Bindable var store: AppStore
    let snapshot: DaySnapshot

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text("End of day").type(20, 650)
                Text(snapshot.day.long(today: store.today)).type(20).foregroundStyle(theme.text3)
            }.frame(height: 26)
            FittingScroll(margin: 4) {
                VStack(alignment: .leading, spacing: 14) {
                    let trackers = snapshot.life.activeTrackers
                    if trackers.isEmpty { Text("No Trackers yet.").foregroundStyle(theme.text3) }
                    LazyVGrid(
                        columns: [GridItem(.flexible(), spacing: 36), GridItem(.flexible())], alignment: .leading, spacing: 6
                    ) {
                        ForEach(trackers) { tracker in
                            HStack(spacing: 8) {
                                Text(tracker.name).foregroundStyle(theme.text2).lineLimit(1)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                // At its full width, so that words after a number stay clear of the ×.
                                TrackerInput(store: store, snapshot: snapshot, tracker: tracker, isLarge: true).fixedSize()
                                let hasValue = snapshot.values[tracker.id] != nil || store.numberError(for: tracker) != nil
                                PlainButton("Clear \(tracker.name)") { Task { await store.record(nil, for: tracker) } } label: {
                                    Icon(glyph: .close).foregroundStyle(theme.text3).frame(width: 18, height: 28)
                                }
                                .opacity(hasValue ? 1 : 0).disabled(!hasValue).accessibilityHidden(!hasValue)
                            }
                            .frame(height: 34)
                        }
                    }
                    VStack(alignment: .leading, spacing: 8) {
                        HStack {
                            Text(store.reflectionQuestion).type(14, 650)
                            Spacer()
                            SaveStatus(text: store.textStatus)
                        }
                        TextArea(name: "Long reflection", text: $store.reflection, lines: 4, startsFocused: true, leave: store.saveOpenText)
                    }
                    stillOpen
                }
            }
            HStack(spacing: 8) {
                PlainButton { store.go(.trackers()) } label: {
                    Text("Edit Trackers").underline().foregroundStyle(theme.text2)
                }
                Spacer()
                Text("Values save as you go").foregroundStyle(theme.text3).padding(.trailing, 8)
                TextButton(title: "Done ⌘↩", size: .page, isPrimary: true, name: "Done") { store.isEndOfDayOpen = false }
            }
            .padding(.top, 6)
        }
        .type(13.5).padding(.horizontal, 22).padding(.vertical, 20).frame(width: 660)
        .background(theme.panel, in: .rect(cornerRadius: 12))
        .overlay { RoundedRectangle(cornerRadius: 12).strokeBorder(theme.text3, lineWidth: 1) }
    }

    /// What the day leaves open, and where it went.
    @ViewBuilder private var stillOpen: some View {
        let open = snapshot.life.stillOpen(after: snapshot.day)
        if !open.isEmpty || store.notice != nil {
            HStack(spacing: 12) {
                if !open.isEmpty {
                    Text("\(open.count) still open").type(14, 650)
                    Placed { frame in
                        TextButton(title: "Move all…", name: "Move all that are still open") {
                            store.show(.move(open.map(\.id)), under: frame())
                        }
                    }
                    .disabled(store.isUnreachable)
                }
                Spacer()
                if let notice = store.notice { NoticeLine(store: store, notice: notice) }
            }
            .frame(height: 28)
        }
    }
}
