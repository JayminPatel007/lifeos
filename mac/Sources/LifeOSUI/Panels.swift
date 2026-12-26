import LifeOSDomain
import SwiftUI

struct Choice: Identifiable {
    let id = UUID()
    let title: String
    /// Why it is there, in a line above it.
    var reason = ""
    /// At the right, and always whole.
    var note = ""
    var isOn = false
    /// The Goal that a Project serves. The list names it once, over its first choice.
    var goal: Goal?
    let run: @MainActor () -> Void
    struct Goal: Equatable { let title: String, hue: Hue? }

    /// "No project", then the Projects under their Goals, or how to get the first one.
    @MainActor static func projects(
        _ store: AppStore, _ alignment: LifeOSDomain.Alignment, chosen: RecordID<Project>?,
        choose: @escaping @MainActor (RecordID<Project>?) -> Void
    ) -> [Choice] {
        let none = Choice(title: "No project", isOn: chosen == nil) { choose(nil) }
        let groups = alignment.projectGroups(with: chosen)
        if groups.isEmpty { return [none] + firstProjects(store, alignment, choose: choose) }
        return [none]
            + groups.flatMap { group in
                group.projects.map { project in
                    Choice(
                        title: project.title, isOn: project.id == chosen,
                        goal: Goal(title: group.goal.title, hue: alignment.hue(of: group.goal))
                    ) { choose(project.id) }
                }
            }
    }
    @MainActor private static func firstProjects(
        _ store: AppStore, _ alignment: LifeOSDomain.Alignment, choose: @escaping @MainActor (RecordID<Project>?) -> Void
    ) -> [Choice] {
        var choices = alignment.firstProjects.map { step in
            switch step {
            case .activate(let project, let goal):
                Choice(title: "Activate \(project.title)", goal: Goal(title: goal.title, hue: alignment.hue(of: goal))) {
                    Task { await store.activate(project, then: choose) }
                }
            case .addProject(let goal):
                Choice(title: "Add a Project", goal: Goal(title: goal.title, hue: alignment.hue(of: goal))) {
                    store.closePanels()
                    store.dialog = .project(goal, editing: nil, choose: choose)
                }
            case .addGoal(let aspiration):
                Choice(title: "Add a Goal", goal: Goal(title: aspiration.title, hue: alignment.hue(of: aspiration.id))) {
                    store.closePanels()
                    store.dialog = .goal(aspiration, editing: nil)
                }
            }
        }
        if choices.isEmpty { choices = [Choice(title: "Add a Life Aspiration") { store.go(.overview) }] }
        choices[0].reason = "A Project links an Action to a Goal"
        return choices
    }
    /// "No Goal", then the ones that something new can be for.
    @MainActor static func goals(
        _ alignment: LifeOSDomain.Alignment?, chosen: RecordID<LifeOSDomain.Goal>?,
        choose: @escaping @MainActor (RecordID<LifeOSDomain.Goal>?) -> Void
    ) -> [Choice] {
        [Choice(title: "No Goal", isOn: chosen == nil) { choose(nil) }]
            + (alignment?.goalsToChoose(with: chosen) ?? []).map { goal in
                Choice(title: goal.title, note: goal.isActive ? "" : goal.status.name, isOn: goal.id == chosen) { choose(goal.id) }
            }
    }
}

/// A menu that opens under a control.
struct Panel: Identifiable {
    enum Content {
        case choices([Choice]), action(RecordID<Action>), move([RecordID<Action>]), goalTopics(RecordID<Goal>), gaps(Gap.Scope), goTo
        case actions(RecordID<Project>)
        /// One that is over, with the way to the others.
        case pastDuoCycle(RecordID<DuoCycle>)
    }
    let id = UUID()
    let content: Content
    let anchor: CGRect
    /// The Action whose menu it is.
    var action: RecordID<Action>? { if case .action(let id) = content { id } else { nil } }
}

/// Every open menu, each over a layer that closes it.
struct PanelLayer: View {
    let store: AppStore
    var body: some View {
        ForEach(store.panels) { panel in
            ZStack(alignment: .topLeading) {
                Color.clear.contentShape(.rect).onTapGesture { store.closePanel() }.accessibilityHidden(true)
                Under(anchor: panel.anchor, isCentered: panel.action != nil) { PanelBox { PanelContent(store: store, content: panel.content) } }
            }
        }
    }

    /// Under its control, or above it when it would leave the window. With room for neither, as low as it goes.
    private struct Under: Layout {
        let anchor: CGRect
        /// The control is at the middle of the menu, and not at its left. At the end of a row, that keeps the menu over the list.
        let isCentered: Bool
        func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
            proposal.replacingUnspecifiedDimensions()
        }
        func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
            for view in subviews {
                let size = view.sizeThatFits(ProposedViewSize(width: nil, height: bounds.height - 16))
                let below = anchor.maxY + 4
                let above = anchor.minY - 4 - size.height, lowest = bounds.height - 8 - size.height
                let y = below <= lowest ? below : above >= 8 ? above : max(8, lowest)
                let x = min(max(8, isCentered ? anchor.midX - size.width / 2 : anchor.minX), bounds.width - 8 - size.width)
                view.place(at: CGPoint(x: bounds.minX + x, y: bounds.minY + y), proposal: ProposedViewSize(size))
            }
        }
    }
}

private struct PanelBox<Content: View>: View {
    @Environment(\.theme) private var theme
    @ViewBuilder let content: Content
    var body: some View {
        FittingScroll { content }.clipShape(.rect(cornerRadius: 12))
            .background(theme.panel, in: .rect(cornerRadius: 12))
            .overlay { RoundedRectangle(cornerRadius: 12).strokeBorder(theme.text3, lineWidth: 1) }
            // Clicks between the controls stay in the menu.
            .contentShape(.rect).onTapGesture {}
    }
}

private struct PanelContent: View {
    let store: AppStore
    let content: Panel.Content
    var body: some View {
        switch content {
        case .choices(let choices): ChoiceList(store: store, choices: choices)
        case .action(let id):
            if let life = store.life, let action = life.actions.first(where: { $0.id == id }) {
                ActionMenu(store: store, life: life, action: action)
            }
        case .move(let ids):
            if let life = store.life {
                let open = life.actions.filter { ids.contains($0.id) && $0.isOpen && !$0.isExpected }, days = Set(open.map(\.doDate))
                VStack(alignment: .leading, spacing: 9) {
                    PanelHeading(title: "Move \(open.count) to")
                    MoveTo(store: store, except: days.count == 1 ? days.first : nil) { day in
                        Task { await store.changeTogether(ids, .move(to: day)) }
                    }
                }
                .padding(14).frame(width: 300, alignment: .leading)
            }
        case .goTo: GoTo(store: store)
        case .actions(let project): if let life = store.life { ProjectActions(store: store, life: life, project: project) }
        case .pastDuoCycle(let id): if let life = store.life { PastDuoCycle(store: store, life: life, id: id) }
        case .goalTopics(let id):
            if let life = store.life, let goal = life.alignment.goal(id) {
                VStack(alignment: .leading, spacing: 9) {
                    PanelHeading(title: "Topics", count: "\(goal.topics.count) of \(Topic.maxPerItem)")
                    TopicPicker(store: store, name: "goal", chosen: goal.topics) { topic in
                        Task {
                            await store.change(goal.id.uuid) { (repository, _) async throws(ServerRefusal) in
                                // As they are now, in case the last pick was still being saved.
                                let topics = store.life?.alignment.goal(goal.id)?.topics ?? goal.topics
                                try await repository.setTopics(topics.toggling(topic), of: goal.id)
                            }
                        }
                    }
                    if let failure = store.failure, !store.isRefused(.newTopic) { ErrorLine(failure.message) }
                }
                .padding(14).frame(width: 300, alignment: .leading)
            }
        case .gaps(let scope):
            if let life = store.life { GapList(store: store, life: life, scope: scope) }
        }
    }
}

/// What a DuoCycle that is over was for, and what came of it.
private struct PastDuoCycle: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let life: LifeData
    let id: RecordID<DuoCycle>
    var body: some View {
        Local(id) { $id in
            let past = life.pastDuoCycles
            if let index = past.firstIndex(where: { $0.id == id }) {
                let cycle = past[index]
                VStack(alignment: .leading, spacing: 12) {
                    HStack(spacing: 8) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(cycle.range(today: life.today)).type(15, 650)
                            Text(cycle.score).foregroundStyle(theme.text2)
                        }
                        Spacer(minLength: 0)
                        IconButton(name: "Earlier DuoCycle", glyph: .left, size: 26) { turn(to: past[index - 1], &id) }.disabled(index == 0)
                        IconButton(name: "Later DuoCycle", glyph: .right, size: 26) { turn(to: past[index + 1], &id) }
                            .disabled(index == past.count - 1)
                    }
                    ForEach(Array(cycle.priorities.enumerated()), id: \.offset) { index, priority in row(index, priority, of: cycle) }
                    theme.line.frame(height: 1)
                    review(of: cycle)
                    if let failure = store.failure { ErrorLine(failure.message) }
                }
                .padding(14).frame(width: 400, alignment: .leading)
            }
        }
    }
    private func turn(to cycle: DuoCycle, _ id: inout RecordID<DuoCycle>) {
        store.saveText(on: [.duoCycle(id)])
        id = cycle.id
    }
    private func review(of cycle: DuoCycle) -> some View {
        let review = store.review(of: cycle.id)
        return VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 10) {
                Text("Review").type(13.5, 650)
                if review.isComplete { Text("Complete").type(12.5, 600).foregroundStyle(theme.done) }
                Spacer(minLength: 0)
                SaveStatus(text: store.status(of: .duoCycle(cycle.id)))
                TextButton(
                    title: review.isComplete ? "Reopen" : "Complete",
                    name: review.isComplete ? "Reopen DuoCycle review" : "Complete DuoCycle review"
                ) {
                    Task { await store.changeReview(of: cycle.id) { review.isComplete ? $0.reopen() : $0.complete() } }
                }.disabled(store.isUnreachable)
            }
            TextArea(
                name: "DuoCycle review", text: Binding(get: { store.review(of: cycle.id).notes }, set: { store.write($0, about: cycle.id) }),
                prompt: "What worked in these weeks, and what will you do differently?", lines: 4,
                isReadOnly: review.isComplete || store.isCompleting, leave: { store.saveText(on: [.duoCycle(cycle.id)]) }
            ).id(cycle.id)
            if review.notes.count > DuoCycleReview.maxCharacters {
                ErrorLine("\(review.notes.count) of \(DuoCycleReview.maxCharacters) characters")
            }
        }
    }
    private func row(_ index: Int, _ priority: DuoCycle.Priority, of cycle: DuoCycle) -> some View {
        HStack(alignment: .top, spacing: 10) {
            Checkbox(name: "Mark \(priority.title) achieved", isOn: priority.isAchieved) {
                Task { await store.toggleAchieved(index, in: cycle.id) }
            }.disabled(store.isUnreachable).padding(.top, 1)
            VStack(alignment: .leading, spacing: 2) {
                Text(priority.title).type(13.5, 650).fixedSize(horizontal: false, vertical: true)
                if let goal = life.alignment.goal(priority.goal) {
                    PlainButton("Open \(goal.title)") { store.open(goal) } label: {
                        HStack(spacing: 8) {
                            Circle().fill(theme.hue(life.alignment.hue(of: goal))).frame(width: 8, height: 8)
                            Text(goal.title).type(12.5).foregroundStyle(theme.text2).lineLimit(1).truncationMode(.tail)
                        }
                    }
                }
            }
            Spacer(minLength: 0)
            Text(priority.isAchieved ? "Achieved" : "Not achieved").type(12.5)
                .foregroundStyle(priority.isAchieved ? theme.done : theme.text3).fixedSize()
        }
    }
}

/// What a Project has left to do, and what is done.
private struct ProjectActions: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let life: LifeData
    let project: RecordID<Project>
    @State private var read: Result<[Action], ServerRefusal>?
    var body: some View {
        let (work, done) = life.actions(in: project, stored: (try? read?.get()) ?? [])
        FittingScroll {
            VStack(alignment: .leading, spacing: 9) {
                if !work.isEmpty {
                    PanelHeading(title: "To do", count: "\(work.ahead.count + work.overdue.count)")
                    list(work.ahead + work.overdue)
                }
                if !done.isEmpty {
                    PanelHeading(title: "Done", count: "\(done.count)").padding(.top, work.isEmpty ? 0 : 6)
                    list(done)
                }
                if case .failure(let refusal) = read { ErrorLine(refusal.message) } else if work.isEmpty && done.isEmpty {
                    Text(read == nil ? "Loading…" : "No Actions yet.").foregroundStyle(theme.text2)
                }
                if let failure = store.failure { ErrorLine(failure.message) }
            }
            .padding(14).frame(width: 400, alignment: .leading)
        }
        .frame(maxHeight: 460)
        .task { read = await store.actions(in: project) }
    }
    private func list(_ actions: [Action]) -> some View {
        VStack(spacing: 0) {
            ForEach(actions) { action in
                ActionLine(store: store, action: action) {
                    store.open(
                        .init(
                            id: action.id, doDate: action.doDate, completedOn: action.completedOn, droppedOn: action.droppedOn,
                            waitingSince: action.waitingSince))
                }
            }
        }
    }
}

private struct PanelHeading: View {
    @Environment(\.theme) private var theme
    let title: String
    var count = ""
    var body: some View {
        HStack(spacing: 8) {
            Text(title).type(12.5, 600).foregroundStyle(theme.text2)
            Text(count).type(12.5).foregroundStyle(theme.text3)
        }
        .frame(height: 16)
    }
}

private struct ChoiceList: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let choices: [Choice]
    private static let row: CGFloat = 30, heading: CGFloat = 28, mostHeight: CGFloat = 420

    private func startsGoal(_ index: Int) -> Bool {
        choices[index].goal != nil && (index == 0 || choices[index].goal != choices[index - 1].goal)
    }

    var body: some View {
        let height =
            CGFloat(choices.count) * Self.row
            + CGFloat(choices.indices.count(where: startsGoal) + choices.count { !$0.reason.isEmpty }) * Self.heading + 12
        let rows = LazyVStack(spacing: 0) {
            ForEach(Array(choices.enumerated()), id: \.element.id) { index, choice in
                if !choice.reason.isEmpty {
                    Text(choice.reason).type(12.5).foregroundStyle(theme.text2).padding(.horizontal, 10).padding(.top, 4)
                        .frame(maxWidth: .infinity, alignment: .leading).frame(height: Self.heading)
                }
                if let goal = choice.goal, startsGoal(index) {
                    HStack(spacing: 8) {
                        Circle().fill(theme.hue(goal.hue)).frame(width: 8, height: 8)
                        Text(goal.title).type(12.5, 600).foregroundStyle(theme.text2).lineLimit(1).truncationMode(.tail)
                    }
                    .padding(.horizontal, 10).padding(.top, 6)
                    .frame(maxWidth: .infinity, alignment: .leading).frame(height: Self.heading).help(goal.title)
                }
                Hovering { hovering in
                    PlainButton([choice.title, choice.note].filter { !$0.isEmpty }.joined(separator: ", ")) {
                        store.closePanel()
                        choice.run()
                    } label: {
                        HStack(spacing: 8) {
                            Text(choice.title).type(13.5, choice.isOn ? 600 : 400).lineLimit(1).truncationMode(.tail)
                                .frame(maxWidth: .infinity, alignment: .leading)
                            if !choice.note.isEmpty { Text(choice.note).foregroundStyle(theme.text3).fixedSize() }
                            if choice.isOn { Icon(glyph: .check) }
                        }
                        .padding(.leading, choice.goal == nil ? 10 : 26).padding(.trailing, 10).frame(height: Self.row)
                        .background(hovering ? theme.raised : .clear, in: .rect(cornerRadius: 6))
                    }
                    .accessibilityHint(choice.goal.map { "Serves \($0.title)" } ?? "")
                }
            }
        }
        .padding(6)
        Group { if height > Self.mostHeight { ScrollView { rows }.frame(height: Self.mostHeight) } else { rows } }
            .frame(width: choices.contains { $0.goal != nil || !$0.note.isEmpty || !$0.reason.isEmpty } ? 280 : 236)
    }
}

/// The days that are chosen most, and a field for any other.
private struct MoveTo: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    /// The day to leave out, because all that would move is on it.
    var except: Day?
    let move: (Day) -> Void
    private struct DateDraft { var text = "", isSubmitted = false }

    var body: some View {
        HStack(spacing: 6) {
            let monday = store.today.monday.adding(7)
            if except != store.today { button("Today", store.today) }
            button("Tomorrow", store.today.adding(1))
            if monday != store.today.adding(1) { button("\(monday.weekdayShort) \(monday.short)", monday) }
        }
        Local(DateDraft()) { $draft in
            let reading = Result { () throws(Day.Unreadable) in try Day(written: draft.text, today: store.today) }
            let day = try? reading.get()
            // Half a date is not a mistake until Return.
            let isWrong = draft.isSubmitted && day == nil
            Field(
                name: "Move to date", text: $draft.text, prompt: "A date, such as Friday or 1 May", isInvalid: isWrong,
                height: 30, startsFocused: true
            ) { if let day { move(day) } else { draft.isSubmitted = true } }
            switch reading {
            case .success(let day):
                let planned = store.planned(on: day).map { ", \($0)" } ?? ""
                Text(day.long(today: store.today) + planned).type(12.5).foregroundStyle(theme.text2)
            case .failure(let why): if isWrong { ErrorLine(why.reason) }
            }
        }
    }

    private func button(_ title: String, _ day: Day) -> some View {
        PlainButton(title) { move(day) } label: {
            VStack(spacing: 1) {
                Text(title).type(12.5, 600)
                if let planned = store.planned(on: day) { Text(planned).type(11.5).foregroundStyle(theme.text2) }
            }
            .fixedSize().padding(.horizontal, 8).frame(minWidth: 76).frame(height: 42)
            .background(theme.raised, in: .rect(cornerRadius: 6))
        }
        .accessibilityValue(store.planned(on: day) ?? "")
    }
}

/// The title of Day or Week. It opens **Go to**.
struct GoToButton: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let title: String
    let size: CGFloat
    var body: some View {
        MenuButton(name: title) { store.show(.goTo, under: $0) } label: {
            HStack(spacing: 5) {
                Text(title).type(size, 650).lineLimit(1).minimumScaleFactor(0.7)
                Icon(glyph: .down).foregroundStyle(theme.text3)
            }
        }
        .help("Go to a date").accessibilityHint("Opens a field to go to a date")
    }
}

/// A date to look at in Day, or its week in Week. It says how the text was read, and offers the other day it could mean.
private struct GoTo: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    private struct DateDraft { var text = "", isSubmitted = false }

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            PanelHeading(title: "Go to")
            Local(DateDraft()) { $draft in
                let reading = Result { () throws(Day.Unreadable) in try Day.toOpen(written: draft.text, today: store.today) }
                let days = (try? reading.get()) ?? []
                let isWrong = draft.isSubmitted && days.isEmpty
                Field(
                    name: "Go to date", text: $draft.text, prompt: "Such as 18 July or last Friday", isInvalid: isWrong, height: 30,
                    startsFocused: true
                ) { if let day = days.first { store.goTo(day) } else { draft.isSubmitted = true } }
                VStack(spacing: 0) {
                    ForEach(days, id: \.self) { day in
                        Hovering { hovering in
                            // Two that differ by the year both say it.
                            let title = day.long(today: days.first { $0.year != day.year } ?? store.today)
                            PlainButton(title) { store.goTo(day) } label: {
                                HStack {
                                    Text(title)
                                    Spacer(minLength: 8)
                                    if day == days.first { Text("Return").type(12.5).foregroundStyle(theme.text3) }
                                }
                                .type(13.5).padding(.horizontal, 10).frame(height: 30)
                                .background(hovering ? theme.raised : .clear, in: .rect(cornerRadius: 6))
                            }
                        }
                    }
                }
                // Half a date is not a mistake until Return.
                if isWrong, case .failure(let why) = reading { ErrorLine(why.reason) }
            }
        }
        .padding(14).frame(width: 300, alignment: .leading)
    }
}

/// What can be done to one Action. `docs/design.md` section 9.1.
private struct ActionMenu: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let life: LifeData
    let action: Action
    private struct TypedState { var submitted: Set<ActionDraft.Field>, saved: [ActionDraft.Field: String] = [:] }

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            PanelHeading(title: "Title")
            title
            note
            if !action.isDone {
                PanelHeading(title: "Move to").padding(.top, 5)
                MoveTo(store: store, except: action.doDate) { day in Task { await store.move(action, to: day) } }
                timeAndDeadline.padding(.top, 5)
            }
            HStack(alignment: .top, spacing: 10) {
                VStack(alignment: .leading, spacing: 9) {
                    PanelHeading(title: "Priority")
                    SelectField(
                        store: store, name: "Priority of \(action.title.text)", chosen: action.priority.name,
                        choices: Priority.allCases.map { priority in
                            Choice(title: priority.name, isOn: priority == action.priority) { change(.prioritize(priority)) }
                        })
                }.frame(width: 108)
                VStack(alignment: .leading, spacing: 9) {
                    PanelHeading(title: "Project")
                    project
                }
            }.padding(.top, 5)
            PanelHeading(title: "Topics", count: "\(action.topics.count) of \(Topic.maxPerItem)").padding(.top, 5)
            TopicPicker(store: store, name: "action", chosen: action.topics) { change(.toggle($0)) }
            if let failure = store.failure, failure.subject == action.id.uuid { ErrorLine(failure.message) }
            theme.line.frame(height: 1).padding(.horizontal, -14).padding(.top, 4)
            VStack(spacing: 0) {
                if !life.people.isEmpty { person }
                if action.isOpen {
                    let whom = life.person(of: action).map { " on \($0.name)" } ?? ""
                    MenuRow(store: store, glyph: .hourglass, title: action.isWaiting ? "Stop waiting\(whom)" : "Mark waiting\(whom)") {
                        change(.wait(since: action.isWaiting ? nil : store.today))
                    }
                }
                if !life.neuroBits.isEmpty { neuroBit }
                if let day = action.missedDay(before: store.today) {
                    MenuRow(store: store, glyph: .check, title: "Done on \(day.short(today: store.today))") {
                        change(.complete(on: day))
                    }
                }
                NotableMenuItems(store: store, item: .action(action.id), title: action.title.text)
                if action.isOpen { MenuRow(store: store, glyph: .close, title: "Drop") {
                    change(.drop(on: store.today))
                    store.didByHand(.drop)
                } }
            }
        }
        .padding(14).frame(width: 300, alignment: .leading)
    }

    private func change(_ change: ActionChange) { Task { await store.apply(change, to: action.id) } }

    /// Return saves it, and the menu stays open. So does any other change, and closing the menu.
    @ViewBuilder private var title: some View {
        let text = store.typedText(in: .title, of: action)
        let problem = Title.problem(with: text), written = try? Title(text)
        // It grows, so that a long title can be read in full.
        Field(
            name: "Title of \(action.title.text)", text: binding(.title), prompt: action.title.text, isInvalid: problem != nil,
            height: 30, startsFocused: action.isDone, grows: true
        ) { Task { await store.saveTyped(in: action.id) } }
        if let problem { ErrorLine(problem) } else if let written, written != action.title {
            Text("Press Return to save.").type(12.5).foregroundStyle(theme.text2)
        }
    }

    /// Under the title without a heading, so that the menu still fits the window. It saves when the keyboard leaves it, too.
    private var note: some View {
        TextArea(
            name: "Note of \(action.title.text)", text: binding(.note), prompt: "Note", lines: 1, mostLines: 8,
            leave: { Task { await store.saveTyped(in: action.id) } })
    }

    private func binding(_ field: ActionDraft.Field) -> Binding<String> {
        Binding(get: { store.typedText(in: field, of: action) }, set: { store.type($0, in: field, of: action) })
    }

    /// Beside each other, so that the menu still fits the window.
    private var timeAndDeadline: some View {
        let fields: [ActionDraft.Field] = [.time, .deadline]
        // Text that is still here from the last time the menu was open could not be saved.
        let left = fields.filter { problem(in: $0) != nil }
        return Local(TypedState(submitted: Set(left))) { $state in
            VStack(alignment: .leading, spacing: 9) {
                HStack(alignment: .top, spacing: 10) {
                    typed(.time, prompt: "Such as 15:30", $state)
                    typed(.deadline, prompt: "Such as 1 May", $state)
                }
                ForEach(fields, id: \.self) { reading(of: $0, isSubmitted: state.submitted.contains($0)) }
                reminder
                if let deadline = action.deadline, action.isOpen, action.doDate > deadline {
                    Text("It is planned for after its deadline.").type(12.5).foregroundStyle(theme.attention)
                }
            }
        }
    }
    /// Offers reminders where the first one would be, and says when macOS holds them back.
    @ViewBuilder private var reminder: some View {
        if store.canRemind, action.isOpen, !action.isWaiting, action.time != nil, action.doDate >= store.today {
            if !store.isReminding {
                TextButton(title: "Remind me at the time of each Action", glyph: .bell) { Task { await store.setReminding(true) } }
            } else if store.isReminderBlocked {
                Text("macOS holds the reminders back. Allow them in System Settings, under Notifications.")
                    .type(12.5).foregroundStyle(theme.attention).fixedSize(horizontal: false, vertical: true)
            }
        }
    }
    private func problem(in field: ActionDraft.Field) -> String? {
        ActionDraft.problem(with: store.typedText(in: field, of: action), in: field, today: store.today)
    }

    /// Saves as the title does. An empty field clears it.
    private func typed(_ field: ActionDraft.Field, prompt: String, _ state: Binding<TypedState>) -> some View {
        let isWrong = state.wrappedValue.submitted.contains(field) && problem(in: field) != nil
        let isSaved = state.wrappedValue.saved[field] == store.typedText(in: field, of: action)
        return VStack(alignment: .leading, spacing: 9) {
            PanelHeading(title: field.rawValue)
            Field(
                name: "\(field.rawValue) of \(action.title.text)", text: binding(field), prompt: prompt, isInvalid: isWrong,
                height: 30, status: isSaved ? "Saved" : nil
            ) { submit(field, state) }
        }
    }
    private func submit(_ field: ActionDraft.Field, _ state: Binding<TypedState>) {
        guard problem(in: field) == nil else {
            state.wrappedValue.submitted.insert(field)
            return
        }
        Task {
            guard await store.saveTyped(in: action.id) == nil else { return }
            let stored = store.life?.actions.first { $0.id == action.id } ?? action
            state.wrappedValue.saved[field] = field.text(of: stored)
        }
    }

    /// Under both fields: what is wrong, or what Return would save, in words.
    @ViewBuilder private func reading(of field: ActionDraft.Field, isSubmitted: Bool) -> some View {
        let text = store.typedText(in: field, of: action)
        if let problem = problem(in: field) {
            if isSubmitted { ErrorLine(problem) }
        } else if text != field.text(of: action), let words = words(for: text, in: field) {
            Text("\(words). Press Return to save.").type(12.5).foregroundStyle(theme.text2)
        }
    }
    private func words(for text: String, in field: ActionDraft.Field) -> String? {
        if field == .time { return TimeOfDay(written: text)?.halfDayText }
        return (try? Day(written: text, today: store.today))?.long(today: store.today)
    }

    private var neuroBit: some View {
        pick("NeuroBit", life.neuroBit(of: action)?.kind.glyph ?? .books, action.neuroBit, from: life.neuroBits.map { ($0.id, $0.title) }) {
            change(.use($0))
        }
    }
    private var person: some View {
        pick("Person", .person, action.person, from: life.people.map { ($0.id, $0.name) }) { change(.setPerson($0)) }
    }

    /// A row and not a field, so that the menu still fits the smallest window.
    private func pick<Item>(
        _ kind: String, _ glyph: Icon.Glyph, _ chosen: RecordID<Item>?, from all: [(id: RecordID<Item>, title: String)],
        choose: @escaping (RecordID<Item>?) -> Void
    ) -> some View {
        let title = all.first { $0.id == chosen }?.title
        return MenuButton(name: "\(kind) of \(action.title.text)") { frame in
            let choices =
                [Choice(title: "No \(kind)", isOn: chosen == nil) { choose(nil) }]
                + all.map { item in Choice(title: item.title, isOn: item.id == chosen) { choose(item.id) } }
            store.show(.choices(choices), under: frame)
        } label: {
            HStack(spacing: 8) {
                Icon(glyph: glyph)
                Text(title ?? "Choose a \(kind)").lineLimit(1).truncationMode(.tail)
                    .frame(maxWidth: .infinity, alignment: .leading)
                Icon(glyph: .down)
            }.frame(minHeight: 28)
        }
        .accessibilityValue(title ?? "none")
    }

    @ViewBuilder private var project: some View {
        if case .routine(let id) = action.link {
            Text(life.alignment.routines.first { $0.id == id }.map { "From the Routine \($0.title)" } ?? "From a Routine")
                .foregroundStyle(theme.text2)
        } else {
            let current: RecordID<Project>? = if case .project(let id) = action.link { id } else { nil }
            SelectField(
                store: store, name: "Project of \(action.title.text)",
                chosen: life.alignment.projects.first { $0.id == current }?.title ?? "No project",
                choices: Choice.projects(store, life.alignment, chosen: current) { change(.link($0)) })
        }
    }
}

/// Mark notable, or edit and remove the mark.
struct NotableMenuItems: View {
    let store: AppStore
    let item: Notable.Item
    let title: String
    var body: some View {
        if let notable = store.life?.notable(item) {
            MenuRow(store: store, glyph: .note, title: "Edit note…") {
                store.dialog = .notable(item, title: title, existing: notable)
            }
            MenuRow(store: store, glyph: .spark, title: "Unmark notable") { Task { await store.unmark(notable) } }
        } else {
            MenuRow(store: store, glyph: .spark, title: "Mark notable…") {
                store.dialog = .notable(item, title: title, existing: nil)
            }
        }
    }
}

/// Closes the menu, then does something.
private struct MenuRow: View {
    let store: AppStore
    let glyph: Icon.Glyph
    let title: String
    let run: () -> Void
    var body: some View {
        PlainButton(title) {
            store.closePanels()
            run()
        } label: {
            HStack(spacing: 8) {
                Icon(glyph: glyph)
                Text(title).lineLimit(1).truncationMode(.tail)
            }.frame(maxWidth: .infinity, minHeight: 28, alignment: .leading)
        }
    }
}

/// A count of what needs attention. It opens the list, where each one has a button that fixes it.
struct GapCount: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let gaps: [Gap]
    let scope: Gap.Scope
    let text: String
    let name: String
    var body: some View {
        MenuButton(name: name) { store.show(.gaps(scope), under: $0) } label: {
            Text(text).underline().multilineTextAlignment(.leading).foregroundStyle(theme.attention)
        }
        .help(gaps.map { "\($0.title): \($0.reason)" }.joined(separator: "\n"))
    }
}

/// Gets something planned for a Goal: an Action, or what has to be there before one.
struct GoalPlanner: View {
    let store: AppStore
    let life: LifeData
    let goal: Goal
    /// Where there is no room for all of the title.
    var isShort = false
    var mostWidth: CGFloat = 240
    var body: some View {
        let step = life.nextStep(for: goal)
        TextButton(
            title: isShort ? short(step) : step.title, size: isShort ? .line : .small, name: "\(step.title) for \(goal.title)",
            mostWidth: mostWidth
        ) {
            store.plan(goal, by: step)
        }
        .help([step.title, step.subject].compactMap { $0 }.joined(separator: ": "))
        .disabled(store.isUnreachable)
    }
    private func short(_ step: NextStep) -> String {
        switch step {
        case .addAction, .addProject: "Add"
        case .activate: "Activate"
        case .resume: "Resume"
        case .setDays: step.title
        }
    }
}

/// Gives a Life Aspiration an active Goal: the one that waits to begin, or a new one.
struct GoalStarter: View {
    let store: AppStore
    let alignment: LifeOSDomain.Alignment
    let aspiration: LifeAspiration
    var body: some View {
        Group {
            if let goal = alignment.nextGoal(of: aspiration.id) {
                TextButton(title: "Activate", name: "Activate \(goal.title)") {
                    Task {
                        await store.change(goal.id.uuid) { (repository, _) async throws(ServerRefusal) in
                            try await repository.set(.active, of: goal.id)
                        }
                    }
                }
                .help("Activate \(goal.title)")
            } else {
                TextButton(title: "Add a Goal", name: "Add a Goal to \(aspiration.title)") {
                    store.closePanels()
                    store.dialog = .goal(aspiration, editing: nil)
                }
            }
        }
        .disabled(store.isUnreachable)
    }
}

private struct GapList: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let life: LifeData
    let scope: Gap.Scope
    private struct Adding { var to: RecordID<Project>?, added = "" }
    var body: some View {
        let gaps = life.gaps(scope)
        Local(Adding()) { $adding in
            VStack(alignment: .leading, spacing: 0) {
                ForEach(gaps) { gap in
                    if case .stalledProject(let project) = gap, project.id == adding.to {
                        NextAction(store: store, project: project, close: { adding.to = nil }) { adding = Adding(added: $0) }
                    } else if case .stalledProject(let project) = gap, scope == .standingStill {
                        // Only the weekly review counts these alone, and it goes on after this.
                        GapRow(store: store, life: life, gap: gap) { adding = Adding(to: project.id) }
                    } else {
                        GapRow(store: store, life: life, gap: gap)
                    }
                }
                // The last one can be fixed from here.
                if gaps.isEmpty { Text("Nothing left to fix.").frame(minHeight: 32) }
                if !adding.added.isEmpty { Text(adding.added).foregroundStyle(theme.text2).frame(minHeight: 32) }
            }
            .padding(14).frame(width: 640, alignment: .leading)
        }
    }
}

/// Takes the next Action of a Project, with its day, where the Project is listed.
private struct NextAction: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let project: Project
    let close: () -> Void
    /// Gets "“Compare three races” is added to Mon 1 Feb".
    let added: (String) -> Void
    private struct Draft: Equatable { var title = "", day: String }

    var body: some View {
        let start = Draft(day: store.dayToPlan.iso)
        Kept(store: store, name: "Next Action", id: project.id.text, initial: start, isTyped: { !$0.title.allSatisfy(\.isWhitespace) }) { $draft, finish in
            let written = WrittenAction(draft.title, today: store.today)
            let reading: Result<Day, Day.Unreadable> =
                written.day.map { .success($0) } ?? Result { () throws(Day.Unreadable) in try Day(written: draft.day, today: store.today) }
            let day = try? reading.get(), title = try? Title(written.title)
            let add = {
                guard let day, let title, !store.isUnreachable else { return }
                Task {
                    let refusal = await store.addAction(title, on: day, at: written.time, by: written.deadline, to: project)
                    finish(refusal)
                    if refusal == nil { added("“\(title.text)” is added to \(day.long(today: store.today)).") }
                }
            }
            VStack(alignment: .leading, spacing: 7) {
                HStack(spacing: 10) {
                    Text(project.title).type(13.5, 600).lineLimit(1).help(project.title)
                    Spacer(minLength: 0)
                    TextButton(title: "Cancel", name: "Cancel the Action") {
                        finish(nil)
                        close()
                    }
                }
                HStack(spacing: 8) {
                    Field(
                        name: "Next Action", text: $draft.title, prompt: "The next thing to do",
                        isInvalid: Title.problem(with: written.title) != nil, height: 32, startsFocused: true, submit: add)
                    Field(name: "Do Date", text: $draft.day, prompt: "Monday or 1 May", isInvalid: day == nil, height: 32, submit: add)
                        .frame(width: 140).disabled(written.day != nil)
                    TextButton(title: "Add", isPrimary: true, name: "Add the Action", action: add)
                        .disabled(day == nil || title == nil || store.isUnreachable)
                }
                Group {
                    if let problem = Title.problem(with: written.title) { ErrorLine(problem) } else if let failure = store.failure {
                        ErrorLine(failure.message)
                    } else {
                        switch reading {
                        case .success(let day):
                            let deadline = written.deadline.map { "by \($0.long(today: store.today))" }
                            Text([day.long(today: store.today), written.time?.text, deadline].compactMap { $0 }.joined(separator: ", "))
                                .foregroundStyle(day < store.today ? theme.attention : theme.text2)
                        case .failure(let why): ErrorLine(why.reason)
                        }
                    }
                }.type(12.5)
            }
            .padding(.vertical, 8)
        }
    }
}

/// One thing to fix, and the button that fixes it.
struct GapRow: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let life: LifeData
    let gap: Gap
    /// Adds the next Action of a Project here. Without it, Day opens for that.
    var addHere: (() -> Void)?
    /// How much of a title has to show for the row to have two buttons.
    private static let leastTitle: CGFloat = 120

    var body: some View {
        // Without the room, the page of the Life Aspiration still has the other button.
        ViewThatFits(in: .horizontal) {
            if life.isSettledByResting(gap) { row(offersRest: true) }
            row(offersRest: false)
        }
        .frame(height: 32)
    }
    private func row(offersRest: Bool) -> some View {
        HStack(spacing: 10) {
            Circle().fill(theme.hue(life.aspiration(of: gap).flatMap(life.alignment.hue(of:)))).frame(width: 10, height: 10)
            Text(gap.title).type(13.5, 600).lineLimit(1).help(gap.title)
                .frame(idealWidth: offersRest ? min(Self.leastTitle, Fonts.width(gap.title, 13.5, 600)) : nil, alignment: .leading)
            if case .aspirationWithoutGoal(let aspiration, _) = gap, let failure = store.failure, failure.subject == aspiration.id.uuid {
                ErrorLine(failure.message).lineLimit(1).help(failure.message)
            } else {
                Text([gap.reason, gap.target.map { "due \($0.short(today: life.today))" }].compactMap { $0 }.joined(separator: ", "))
                    .foregroundStyle(theme.attention).fixedSize()
            }
            Spacer(minLength: 0)
            switch gap {
            case .stalledProject(let project):
                TextButton(title: "Add an Action", name: "Add an Action to \(project.title)") {
                    if let addHere { addHere() } else { store.planAction(for: project) }
                }
            case .unplannedGoal(let goal): GoalPlanner(store: store, life: life, goal: goal)
            case .idleRoutine(let routine, _):
                TextButton(title: "Set days", name: "Set days for \(routine.title)") {
                    if let goal = life.alignment.goal(routine.goal) { store.plan(goal, by: .setDays(routine)) }
                }
                .disabled(store.isUnreachable)
            case .aspirationWithoutGoal(let aspiration, _):
                HStack(spacing: 6) {
                    if offersRest { ActivityButton(store: store, aspiration: aspiration, size: .small) }
                    GoalStarter(store: store, alignment: life.alignment, aspiration: aspiration)
                }
            }
        }
    }
}
