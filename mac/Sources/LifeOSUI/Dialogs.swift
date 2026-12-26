import LifeOSDomain
import SwiftUI

/// The forms. Each is a dialog over the open screen.
enum Dialog {
    case goal(LifeAspiration, editing: Goal?)
    /// `choose` links something to a new one, which is then active at once.
    case project(Goal, editing: Project?, choose: (@MainActor (RecordID<Project>) -> Void)? = nil)
    /// A new one starts with the Goal, the title and the days, if any. `created` gets it once it is stored.
    case routine(
        Goal?, editing: Routine?, title: String = "", days: RoutineDays = .none, created: (@MainActor (Routine) -> Void)? = nil)
    /// A new one starts on `start`, or after the last one there is.
    case duoCycle(editing: DuoCycle?, start: Day? = nil)
    case purpose(PillarsAndPurpose)
    case principles(GuidingPrinciples)
    case topic(editing: Topic?, title: String)
    case neuroBit(editing: NeuroBit?, topics: [RecordID<Topic>], title: String)
    case person(editing: Person?, name: String)
    case notable(Notable.Item, title: String, existing: Notable?)
    case extensions

    /// Opens with a title that was typed in the field before it.
    var startsTyped: Bool {
        switch self {
        case .topic(nil, let title), .neuroBit(nil, _, let title), .person(nil, let title): !title.isEmpty
        default: false
        }
    }
}

struct DialogLayer: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let dialog: Dialog
    var body: some View {
        ZStack {
            // A click here does nothing, so typed text is never lost.
            theme.scrim.contentShape(.rect).onTapGesture {}.accessibilityHidden(true)
            Group {
                switch dialog {
                case .goal(let aspiration, let goal): GoalForm(store: store, aspiration: aspiration, editing: goal)
                case .project(let goal, let project, let choose): ProjectForm(store: store, goal: goal, editing: project, choose: choose)
                case .routine(let goal, let routine, let title, let days, let created):
                    RoutineForm(store: store, goal: goal, editing: routine, title: title, days: days, created: created)
                case .duoCycle(let cycle, let start): DuoCycleForm(store: store, editing: cycle, start: start)
                case .purpose(let stored): PurposeForm(store: store, stored: stored)
                case .principles(let stored): PrinciplesForm(store: store, stored: stored)
                case .topic(let topic, let title): TopicForm(store: store, editing: topic, title: title)
                case .neuroBit(let bit, let topics, let title):
                    NeuroBitForm(store: store, editing: bit, topics: topics, title: title)
                case .person(let person, let name): PersonForm(store: store, editing: person, name: name)
                case .notable(let item, let title, let existing):
                    NotableForm(store: store, item: item, title: title, existing: existing)
                case .extensions: ExtensionsForm(store: store)
                }
            }
        }
        .transition(.opacity)
    }
}

/// What is typed in a form. The store knows when it is no longer what the form
/// opened with, so that Escape does not throw it away.
private struct FormDraft<Value: Equatable, Content: View>: View {
    private struct Typed { let opened: Value, form: Int, value: Value }
    private let store: AppStore
    private let opened: () -> Value
    private let content: (Binding<Value>) -> Content
    init(_ store: AppStore, _ opened: @autoclosure @escaping () -> Value, @ViewBuilder content: @escaping (Binding<Value>) -> Content) {
        (self.store, self.opened, self.content) = (store, opened, content)
    }
    private var start: Typed {
        let value = opened()
        return Typed(opened: value, form: store.dialogNumber, value: value)
    }
    var body: some View {
        Local(start) { $typed in
            content(
                Binding(
                    get: { typed.value },
                    set: {
                        // A field also sets its text when the keyboard leaves it.
                        guard $0 != typed.value else { return }
                        typed = Typed(opened: typed.opened, form: typed.form, value: $0)
                        store.formChanged(typed.form, isTyped: $0 != typed.opened)
                    }))
        }
    }
}

/// A dialog's box, title, error, and buttons.
private struct DialogBox<Content: View>: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let title: String
    var width: CGFloat = 520
    let verb: String
    let canSave: Bool
    /// What is still to fill in, while `canSave` is off.
    var missing = ""
    /// What takes away the thing that the form is about, with a way back.
    var remove: (() async -> ServerRefusal?)?
    /// Returns what the server refused.
    let save: () async -> ServerRefusal?
    @ViewBuilder let content: (_ submit: @escaping () -> Void) -> Content

    var body: some View {
        Local(false) { $isSaving in
            let run = { (work: @escaping () async -> ServerRefusal?) in
                guard !isSaving, !store.isUnreachable else { return }
                isSaving = true
                Task {
                    let refusal = await work()
                    isSaving = false
                    if let refusal {
                        if store.dialog != nil { store.refuse(refusal.message, typedIn: .form) }
                    } else {
                        store.dialog = nil
                    }
                }
            }
            let submit = { if canSave, !store.isNamingTopic { run(save) } }
            VStack(alignment: .leading, spacing: 14) {
                Text(title).type(20, 650).frame(height: 26).accessibilityAddTraits(.isHeader)
                FittingScroll(margin: 4) { VStack(alignment: .leading, spacing: 14) { content(submit) } }
                if store.isAskingToDiscard { question } else { buttons(isSaving, submit, remove.map { remove in { run(remove) } }) }
            }
            .type(13.5).padding(24).frame(width: width)
            .background(theme.panel, in: .rect(cornerRadius: 14))
            .overlay { RoundedRectangle(cornerRadius: 14).strokeBorder(theme.line, lineWidth: 1) }
            .padding(.vertical, 12)
        }
    }

    private func buttons(_ isSaving: Bool, _ submit: @escaping () -> Void, _ remove: (() -> Void)?) -> some View {
        HStack(spacing: 8) {
            if let remove { TextButton(title: "Remove", size: .page, action: remove).disabled(isSaving || store.isUnreachable) }
            if store.isRefused(.form), let failure = store.failure {
                ErrorLine(failure.message)
            } else if canSave, store.isNamingTopic {
                Text("Press Return in the new Topic, or Escape.").type(12.5).foregroundStyle(theme.text2)
            } else if !canSave, !missing.isEmpty {
                Text(missing).type(12.5).foregroundStyle(theme.text2)
            }
            Spacer(minLength: 0)
            TextButton(title: "Cancel", size: .page) { store.dialog = nil }
            if isSaving {
                Text("Saving…").type(12.5).foregroundStyle(theme.text2).frame(height: 32)
            } else {
                TextButton(title: verb, size: .page, isPrimary: true, action: submit)
                    .disabled(!canSave || store.isNamingTopic || store.isUnreachable)
            }
        }
        .padding(.top, 6)
    }

    /// In place of the buttons, after Escape in a form with something typed.
    private var question: some View {
        HStack(spacing: 8) {
            Text("Discard what you typed?").type(13.5, 600)
            Spacer(minLength: 0)
            TextButton(title: "Discard ⌘D", size: .page, name: "Discard") { store.dialog = nil }
            TextButton(title: "Keep editing", size: .page, isPrimary: true) { store.keepEditing() }
        }
        .padding(.top, 6)
    }
}

/// A label column of 86, then the field, and a hint or an error under it.
private struct FormRow<Content: View>: View {
    @Environment(\.theme) private var theme
    let label: String
    var hint = ""
    /// The hint is about something that may be a mistake.
    var isDoubtful = false
    var error: String?
    @ViewBuilder let content: Content
    var body: some View {
        HStack(alignment: .top, spacing: 0) {
            Text(label).foregroundStyle(theme.text2).frame(width: 86, height: 36, alignment: .leading)
            VStack(alignment: .leading, spacing: 5) {
                content
                if let error { ErrorLine(error) } else if !hint.isEmpty {
                    Text(hint).type(12.5).foregroundStyle(isDoubtful ? theme.attention : theme.text2)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

private struct Under: View {
    @Environment(\.theme) private var theme
    let hue: Hue?
    let title: String
    var body: some View {
        HStack(spacing: 8) {
            Circle().fill(theme.hue(hue)).frame(width: 10, height: 10)
            Text(title).foregroundStyle(theme.text2).lineLimit(1)
        }
    }
}

/// A date in words, so that it shows how it was read.
private struct DateRow: View {
    let store: AppStore
    let label, hint: String
    /// The date before this edit, which may be past.
    var stored: Day?
    /// What is wrong with a date that can be read.
    var problem: (Day) -> String? = { _ in nil }
    /// One to fill in with a press while there is none.
    var offer: (title: String, day: Day)?
    @Binding var text: String
    let submit: () -> Void
    var body: some View {
        let reading = Result { () throws(Day.Unreadable) in try Day(written: text, today: store.today) }
        let day = try? reading.get()
        let isPast = day.map { $0 < store.today && $0 != stored } ?? false
        let words = day.map { $0.long(today: store.today) + (isPast ? ". That is in the past." : "") }
        let error: String? = if case .failure(let why) = reading, why != .notADate { why.reason } else { day.flatMap(problem) }
        FormRow(
            label: label, hint: text.isEmpty ? hint : words ?? "Such as 1 May 2027 or 2027-05-01.", isDoubtful: isPast,
            error: error
        ) {
            HStack(spacing: 8) {
                Field(name: label, text: $text, prompt: "1 May 2027", isInvalid: error != nil, submit: submit).frame(width: 180)
                if let offer, text.isEmpty {
                    TextButton(title: offer.title, name: "\(offer.title), \(offer.day.short(today: store.today))") { text = offer.day.iso }
                }
            }
        }
    }
}

/// The date in a field that may stay empty. The outer `nil` is for a text that is no date.
private func optionalDay(_ text: String, today: Day) -> Day?? {
    trimmed(text).isEmpty ? .some(nil) : (try? Day(written: text, today: today)).map(Optional.some)
}

/// "Still needs a title and a target date."
private func stillNeeds(title: Title?, target: Day?) -> String {
    let parts = [title == nil ? "a title" : nil, target == nil ? "a target date" : nil].compactMap { $0 }
    return parts.isEmpty ? "" : "Still needs \(parts.joined(separator: " and "))."
}
private func trimmed(_ text: String) -> String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

// MARK: Alignment

private struct GoalForm: View {
    let store: AppStore
    let aspiration: LifeAspiration
    let editing: Goal?
    private struct Draft: Equatable {
        var title, target, start: String, topics: [RecordID<Topic>], aspiration: LifeAspiration, tracker: RecordID<Tracker>?, number: String
        var id: RecordID<Goal>
    }
    private var draft: Draft {
        Draft(
            title: editing?.title ?? "", target: editing?.target.iso ?? "", start: editing?.startsOn?.iso ?? "", topics: editing?.topics ?? [],
            aspiration: aspiration, tracker: editing?.tracker, number: editing?.numberToReach ?? "", id: editing?.id ?? RecordID())
    }
    private var nextDuoCycle: (title: String, day: Day)? {
        (store.life?.nextDuoCycle).map { ("With the next DuoCycle", $0.start) }
            ?? (store.life?.duoCycle).map { ("After this DuoCycle", $0.lastDay.adding(1)) }
    }
    var body: some View {
        FormDraft(store, draft) { $draft in
            let title = try? Title(draft.title), target = try? Day(written: draft.target, today: store.today)
            let tracker = store.life?.trackers.first { $0.id == draft.tracker }, number = tracker?.isNumber == true ? trimmed(draft.number) : ""
            let hasStart = editing == nil || editing?.status == .notStarted
            let start = hasStart ? optionalDay(draft.start, today: store.today) : .some(editing?.startsOn)
            let startsLate = { (start: Day) in target.map { start > $0 } == true ? "It has to start by its target." : nil }
            let wrongNumber = number.isEmpty ? nil : tracker?.problem(withNumber: number)
            DialogBox(
                store: store, title: editing == nil ? "New Goal" : "Edit Goal", verb: editing == nil ? "Create" : "Save",
                canSave: title != nil && target != nil && wrongNumber == nil && start != nil && (start ?? nil).flatMap(startsLate) == nil,
                missing: stillNeeds(title: title, target: target)
            ) {
                guard let title, let target, let start else { return nil }
                let goal = Goal(
                    id: draft.id, aspiration: draft.aspiration.id, title: title.text, target: target,
                    status: editing?.status ?? .notStarted, topics: draft.topics,
                    createdOn: editing?.createdOn ?? store.today, tracker: draft.tracker,
                    numberToReach: number.isEmpty ? nil : number, startsOn: start)
                let refusal = await store.change { (repository, _) async throws(ServerRefusal) in
                    if editing == nil { try await repository.create(goal) } else { try await repository.save(goal) }
                }
                if refusal == nil { store.open(goal) }
                return refusal
            } content: { submit in
                if editing == nil {
                    Under(hue: store.life?.alignment.hue(of: aspiration.id), title: aspiration.title)
                } else {
                    FormRow(label: "Serves") {
                        SelectField(
                            store: store, name: "Life Aspiration", chosen: draft.aspiration.title,
                            choices: (store.life?.alignment.aspirations ?? []).map { choice in
                                Choice(title: choice.title, isOn: choice.id == draft.aspiration.id) { draft.aspiration = choice }
                            })
                    }
                }
                FormRow(label: "Title", error: Title.problem(with: draft.title)) {
                    Field(
                        name: "Title", text: $draft.title, prompt: "What will be true when it is done?",
                        isInvalid: Title.problem(with: draft.title) != nil, startsFocused: true, submit: submit)
                }
                DateRow(
                    store: store, label: "Target", hint: "3 to 12 months away works best.", stored: editing?.target,
                    text: $draft.target, submit: submit)
                if hasStart {
                    DateRow(
                        store: store, label: "Starts", hint: "Optional. It becomes active by itself that day.", stored: editing?.startsOn,
                        problem: startsLate, offer: nextDuoCycle, text: $draft.start, submit: submit)
                }
                TopicsRow(store: store, topics: $draft.topics)
                TrackerRow(store: store, tracker: $draft.tracker)
                if let tracker, tracker.isNumber {
                    FormRow(label: "To reach", hint: "Optional. The latest value counts toward it, as “8 of 20”.", error: wrongNumber) {
                        Field(
                            name: "Number to reach", text: $draft.number, isInvalid: wrongNumber != nil, submit: submit
                        ).frame(width: 140)
                    }
                }
            }
        }
    }
}

/// What measures a Goal. Not there before the first Tracker is.
private struct TrackerRow: View {
    let store: AppStore
    @Binding var tracker: RecordID<Tracker>?
    var body: some View {
        // An archived one is offered only where it is already chosen.
        let trackers = (store.life?.trackers ?? []).filter { !$0.isArchived || $0.id == tracker }
        let name = { (tracker: Tracker) in tracker.isArchived ? "\(tracker.name), archived" : tracker.name }
        if !trackers.isEmpty {
            FormRow(label: "Tracker", hint: tracker == nil ? "Optional. Shows how the Goal is going." : "") {
                SelectField(
                    store: store, name: "Tracker", chosen: trackers.first { $0.id == tracker }.map(name) ?? "No Tracker",
                    choices: [Choice(title: "No Tracker", isOn: tracker == nil) { tracker = nil }]
                        + trackers.map { choice in
                            Choice(title: name(choice), isOn: choice.id == tracker) { tracker = choice.id }
                        })
            }
        }
    }
}

private struct TopicsRow: View {
    let store: AppStore
    @Binding var topics: [RecordID<Topic>]
    var body: some View {
        let isNaming = store.isNamingTopic
        FormRow(label: "Topics", hint: isNaming ? "Return adds the new Topic." : topics.isEmpty ? "Optional, up to 5" : "\(topics.count) of 5") {
            TopicPicker(store: store, name: "form", chosen: topics) { topics = topics.toggling($0) }.padding(.top, 4)
        }
    }
}

private struct ProjectForm: View {
    let store: AppStore
    let goal: Goal
    let editing: Project?
    let choose: (@MainActor (RecordID<Project>) -> Void)?
    private struct Draft: Equatable { var title, target: String, id: RecordID<Project> }
    private var draft: Draft {
        Draft(title: editing?.title ?? "", target: editing?.target.iso ?? "", id: editing?.id ?? RecordID())
    }
    var body: some View {
        FormDraft(store, draft) { $draft in
            let title = try? Title(draft.title), target = try? Day(written: draft.target, today: store.today)
            DialogBox(
                store: store, title: editing == nil ? "New Project" : "Edit Project",
                verb: editing == nil ? "Create" : "Save", canSave: title != nil && target != nil,
                missing: stillNeeds(title: title, target: target)
            ) {
                guard let title, let target else { return nil }
                let project = Project(
                    id: draft.id, goal: goal.id, title: title.text, target: target, status: editing?.status ?? .planned)
                let refusal = await store.change { (repository, _) async throws(ServerRefusal) in
                    if editing == nil { try await repository.create(project) } else { try await repository.save(project) }
                    if choose != nil { try await repository.set(.active, of: project.id) }
                }
                if refusal == nil, let choose {
                    store.dialog = nil
                    choose(project.id)
                }
                return refusal
            } content: { submit in
                Under(hue: store.life?.alignment.hue(of: goal), title: goal.title)
                FormRow(label: "Title", error: Title.problem(with: draft.title)) {
                    Field(
                        name: "Title", text: $draft.title, prompt: "What will be finished?",
                        isInvalid: Title.problem(with: draft.title) != nil, startsFocused: true, submit: submit)
                }
                DateRow(store: store, label: "Target", hint: "", stored: editing?.target, text: $draft.target, submit: submit)
            }
        }
    }
}

private struct RoutineForm: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let goal: Goal?
    let editing: Routine?
    let title: String
    let days: RoutineDays
    let created: (@MainActor (Routine) -> Void)?
    /// It keeps what is chosen of either kind of days, so that looking at the other loses nothing.
    private struct Draft: Equatable {
        var title, start: String, goal: Goal?, isMonthly = false, weekdays = Weekdays(), monthDay = MonthDay.all[0], id: RecordID<Routine>
        var days: RoutineDays { isMonthly ? .monthly(monthDay) : .weekly(weekdays) }
    }
    private var draft: Draft {
        var draft = Draft(
            title: editing?.title ?? title, start: editing?.startsOn?.iso ?? "", goal: goal, id: editing?.id ?? RecordID())
        switch editing?.days ?? days {
        case .weekly(let days): draft.weekdays = days
        case .monthly(let day): (draft.isMonthly, draft.monthDay) = (true, day)
        }
        return draft
    }
    var body: some View {
        FormDraft(store, draft) { $draft in
            let title = try? Title(draft.title), start = optionalDay(draft.start, today: store.today)
            DialogBox(
                store: store, title: editing == nil ? "New Routine" : "Edit Routine",
                verb: editing == nil ? "Create" : "Save", canSave: title != nil && start != nil
            ) {
                guard let title, let start else { return nil }
                let routine = Routine(
                    id: draft.id, goal: draft.goal?.id, title: title.text, status: editing?.status ?? .active, days: draft.days,
                    startsOn: start, createdOn: editing?.createdOn ?? store.today)
                let refusal = await store.change { (repository, _) async throws(ServerRefusal) in
                    if editing == nil { try await repository.create(routine) } else { try await repository.save(routine) }
                }
                if refusal == nil, let created {
                    store.dialog = nil
                    created(routine)
                }
                return refusal
            } content: { submit in
                if editing != nil, let goal { Under(hue: store.life?.alignment.hue(of: goal), title: goal.title) }
                FormRow(label: "Title", error: Title.problem(with: draft.title)) {
                    Field(
                        name: "Title", text: $draft.title, prompt: "What do you do again and again?",
                        isInvalid: Title.problem(with: draft.title) != nil, startsFocused: true, submit: submit)
                }
                if editing == nil { goalRow($draft.goal) }
                FormRow(
                    label: "Days",
                    hint: draft.days.isEmpty
                        ? "Choose the days it comes on your list by itself. With none, you add it with “Add today”."
                        : "It comes on your list by itself: \(draft.days.summary)."
                ) {
                    VStack(alignment: .leading, spacing: 6) {
                        SegmentedControl(
                            segments: [(false, "Days of the week"), (true, "Every month")], chosen: draft.isMonthly, size: .form
                        ) { draft.isMonthly = $0 }
                        if draft.isMonthly {
                            // Seven in a row, as in a calendar.
                            LazyVGrid(columns: Array(repeating: GridItem(.fixed(46), spacing: 6), count: 7), alignment: .leading, spacing: 6) {
                                ForEach(MonthDay.all, id: \.number) { day in
                                    toggle("Day \(day.number)", "\(day.number)", isOn: day == draft.monthDay) { draft.monthDay = day }
                                }
                            }
                        } else {
                            weekdays($draft.weekdays)
                        }
                    }
                }
                DateRow(
                    store: store, label: "Starts", hint: startHint(draft.goal), stored: editing?.startsOn, text: $draft.start, submit: submit)
            }
        }
    }

    private func goalRow(_ goal: Binding<Goal?>) -> some View {
        let chosen = goal.wrappedValue
        return FormRow(label: "Goal", hint: chosen == nil ? "Optional. Without one, it is under Upkeep, such as a chore." : "") {
            SelectField(
                store: store, name: "Goal", chosen: chosen?.title ?? "No Goal",
                choices: Choice.goals(store.life?.alignment, chosen: chosen?.id) { id in goal.wrappedValue = store.life?.alignment.goal(id) })
        }
    }
    private func startHint(_ goal: Goal?) -> String {
        let own = "Optional. It brings nothing by itself before that day."
        guard let goal, goal.status == .notStarted else { return own }
        return goal.startsOn.map { "Optional. The Goal starts on \($0.short(today: store.today))." } ?? "Optional. It waits for the Goal as well."
    }
    private func weekdays(_ days: Binding<Weekdays>) -> some View {
        HStack(spacing: 6) {
            ForEach(Weekdays.names.indices, id: \.self) { index in
                let name = Weekdays.names[index]
                toggle(name, String(name.prefix(3)), isOn: days.wrappedValue.includes(weekday: index)) {
                    days.wrappedValue.toggle(weekday: index)
                }
            }
        }
        .frame(height: 36)
    }
    private func toggle(_ name: String, _ title: String, isOn: Bool, _ action: @escaping () -> Void) -> some View {
        PlainButton(name, action: action) {
            Text(title).type(13, isOn ? 600 : 400)
                .foregroundStyle(isOn ? theme.onAccent : theme.text2).frame(width: 46, height: 28)
                .background {
                    RoundedRectangle(cornerRadius: 6).fill(isOn ? theme.accent : .clear)
                        .strokeBorder(isOn ? .clear : theme.text3, lineWidth: 1)
                }
        }
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

private struct PurposeForm: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let stored: PillarsAndPurpose
    private struct Draft: Equatable { var purpose: String, pillars: [String] }
    var body: some View {
        FormDraft(store, Draft(purpose: stored.purpose, pillars: stored.pillars)) { $draft in
            let problems = PillarsAndPurpose.problems(in: draft.pillars)
            DialogBox(store: store, title: "Purpose and Pillars", width: 560, verb: "Save", canSave: problems.isEmpty) {
                let new = PillarsAndPurpose(
                    purpose: trimmed(draft.purpose), pillars: draft.pillars.map(trimmed), version: stored.version)
                return await store.change { (repository, _) async throws(ServerRefusal) in
                    try await repository.save(new)
                }
            } content: { submit in
                FormRow(label: "Purpose") {
                    TextArea(
                        name: "Purpose", text: $draft.purpose, prompt: "What is your life for?", lines: 3, startsFocused: true)
                }
                FormRow(label: "Pillars", hint: "Two to six work best.") {
                    ForEach(draft.pillars.indices, id: \.self) { index in
                        // An empty new field is not a mistake yet.
                        let error = draft.pillars[index].isEmpty ? nil : problems[index]
                        HStack(spacing: 8) {
                            Field(
                                name: "Pillar \(index + 1)",
                                text: Binding(
                                    get: { index < draft.pillars.count ? draft.pillars[index] : "" },
                                    set: { if index < draft.pillars.count { draft.pillars[index] = $0 } }),
                                isInvalid: error != nil,
                                // Only a new one appears empty.
                                startsFocused: draft.pillars[index].isEmpty, submit: submit)
                            IconButton(name: "Remove Pillar \(index + 1)", glyph: .close) {
                                draft.pillars.remove(at: index)
                            }
                        }
                        if let error { ErrorLine(error) }
                    }
                    if draft.pillars.count < PillarsAndPurpose.maxPillars {
                        TextButton(title: "Add Pillar", size: .footer) { draft.pillars.append("") }
                    }
                }
            }
        }
    }
}

private struct PrinciplesForm: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let stored: GuidingPrinciples
    var body: some View {
        FormDraft(store, stored.text) { $text in
            DialogBox(store: store, title: "Guiding Principles", width: 720, verb: "Save", canSave: true) {
                let new = GuidingPrinciples(text: trimmed(text), version: stored.version)
                return await store.change { (repository, _) async throws(ServerRefusal) in
                    try await repository.save(new)
                }
            } content: { _ in
                TextArea(
                    name: "Guiding Principles", text: $text, prompt: "What do you live by?", lines: 16, mostLines: 22,
                    startsFocused: true, isMarkdown: true)
                Text(verbatim: "Markdown works here: # heading, **bold**, ==highlight==, - [ ] task, > quote, and tables.")
                    .type(12.5).foregroundStyle(theme.text2).fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

// MARK: DuoCycle

private struct DuoCycleForm: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let editing: DuoCycle?
    let start: Day?
    private struct Draft: Equatable {
        var start: String
        var priorities: [DuoCycle.Priority]
        var id = RecordID<DuoCycle>()
    }

    private var draft: Draft {
        let empty = DuoCycle.Priority(title: "")
        if let editing {
            let missing = DuoCycle.maxPriorities - editing.priorities.count
            return Draft(start: editing.start.iso, priorities: editing.priorities + Array(repeating: empty, count: missing))
        }
        let start = start ?? store.life?.nextDuoCycleStart ?? store.today.adding(6).monday
        return Draft(start: start.iso, priorities: Array(repeating: empty, count: DuoCycle.maxPriorities))
    }

    var body: some View {
        FormDraft(store, draft) { $draft in
            let others = (store.life?.duoCycles ?? []).filter { $0.id != editing?.id }
            // Once it has begun, its start is a fact.
            let canMove = editing?.isAhead(of: store.today) ?? true
            let startError: String? = {
                guard canMove else { return nil }
                do throws(DuoCycle.Invalid) { _ = try DuoCycle.checkedStart(draft.start, today: store.today, existing: others) } catch {
                    return error == .unreadable(.notADate) ? nil : error.reason
                }
                return nil
            }()
            let cycle: DuoCycle? = {
                if var editing {
                    let replanned: Void? = try? editing.replan(
                        start: draft.start, today: store.today, priorities: draft.priorities, existing: others)
                    return replanned.map { editing }
                }
                guard
                    let new = try? DuoCycle.new(
                        start: draft.start, today: store.today, priorities: draft.priorities, existing: others)
                else { return nil }
                return DuoCycle(id: draft.id, start: new.start, priorities: new.priorities)
            }()
            DialogBox(
                store: store, title: editing == nil ? "New DuoCycle" : "Edit DuoCycle", width: 680,
                verb: editing == nil ? "Create" : "Save", canSave: cycle != nil,
                missing: draft.priorities.allSatisfy { trimmed($0.title).isEmpty } ? DuoCycle.Invalid.noPriority.reason : "",
                remove: canMove ? editing.map { cycle in { await store.remove(cycle) } } : nil
            ) {
                guard let cycle else { return nil }
                return await store.change { (repository, today) async throws(ServerRefusal) in
                    if editing == nil {
                        try await repository.create(cycle)
                    } else {
                        try await repository.save(cycle, today: today)
                    }
                }
            } content: { submit in
                Text("Eight weeks toward one to three priorities. They lock when the second week begins.")
                    .foregroundStyle(theme.text2)
                let start = try? Day(written: draft.start, today: store.today)
                FormRow(
                    label: "Starts", hint: start?.long(today: store.today) ?? "Such as 1 March or 2027-03-01.",
                    error: startError
                ) {
                    Field(
                        name: "Starts", text: $draft.start, prompt: "1 March", isInvalid: startError != nil,
                        startsFocused: editing == nil, submit: submit
                    ).disabled(!canMove)
                }
                ForEach(0..<DuoCycle.maxPriorities, id: \.self) { index in
                    let priority = draft.priorities[index]
                    FormRow(label: "Priority \(index + 1)") {
                        HStack(spacing: 8) {
                            Field(
                                name: "Priority \(index + 1)",
                                text: Binding(
                                    get: { draft.priorities[index].title },
                                    set: {
                                        draft.priorities[index] = .init(
                                            title: $0, goal: priority.goal, isAchieved: priority.isAchieved)
                                    }),
                                prompt: index == 0 ? "What would make it a success?" : "Optional",
                                startsFocused: editing != nil && index == 0, submit: submit)
                            goalSelect(priority, index) { goal in
                                draft.priorities[index] = .init(
                                    title: draft.priorities[index].title, goal: goal, isAchieved: priority.isAchieved)
                            }
                            .frame(width: 236)
                        }
                    }
                }
            }
        }
    }

    private func goalSelect(
        _ priority: DuoCycle.Priority, _ index: Int, choose: @escaping @MainActor (RecordID<Goal>?) -> Void
    ) -> some View {
        let alignment = store.life?.alignment
        return SelectField(
            store: store, name: "Goal of priority \(index + 1)",
            chosen: alignment?.goal(priority.goal)?.title ?? "No Goal",
            choices: Choice.goals(alignment, chosen: priority.goal, choose: choose))
    }
}

// MARK: Knowledge

private struct TopicForm: View {
    let store: AppStore
    let editing: Topic?
    let title: String
    private struct Draft: Equatable { var title: String, details: String, id = RecordID<Topic>() }
    var body: some View {
        FormDraft(store, Draft(title: editing?.title ?? title, details: editing?.details ?? "")) { $draft in
            let taken = store.life?.topics.filter { $0.id != editing?.id }.named(draft.title)
            let error = taken.map { "Another Topic is named \($0.title)." } ?? Title.problem(with: draft.title)
            DialogBox(
                store: store, title: editing == nil ? "New Topic" : "Edit Topic", verb: editing == nil ? "Create" : "Save",
                canSave: !trimmed(draft.title).isEmpty && error == nil
            ) {
                let topic = Topic(
                    id: editing?.id ?? draft.id, title: trimmed(draft.title), details: trimmed(draft.details))
                return await store.change { (repository, _) async throws(ServerRefusal) in
                    if editing == nil { try await repository.create(topic) } else { try await repository.save(topic) }
                }
            } content: { submit in
                FormRow(label: "Title", error: error) {
                    Field(
                        name: "Title", text: $draft.title, prompt: "Running", isInvalid: error != nil,
                        startsFocused: true, submit: submit)
                }
                FormRow(label: "Description") {
                    Field(name: "Description", text: $draft.details, prompt: "What belongs here? (optional)", submit: submit)
                }
            }
        }
    }
}

private struct NeuroBitForm: View {
    enum KindName: String, CaseIterable {
        case media = "Media", note = "Note", document = "Document"
        var titlePrompt: String {
            switch self {
            case .media: "A book, a course, a podcast…"
            case .note: "What you worked out, in a few words"
            case .document: "A guide, a contract, a plan…"
            }
        }
        var textPrompt: String {
            switch self {
            case .media: "Why it is on your list, and who told you about it"
            case .note: "In your own words"
            case .document: "What it is for"
            }
        }
    }
    let store: AppStore
    let editing: NeuroBit?
    let topics: [RecordID<Topic>]
    let title: String
    private struct Draft: Equatable {
        var kind = KindName.media, title = "", url = "", body = ""
        var topics: [RecordID<Topic>] = []
        var id = RecordID<NeuroBit>()
    }
    private var draft: Draft {
        guard let bit = editing else { return Draft(title: title, topics: topics) }
        return Draft(
            kind: KindName(rawValue: bit.kind.name)!, title: bit.title, url: bit.url, body: bit.body, topics: bit.topics,
            id: bit.id)
    }

    var body: some View {
        FormDraft(store, draft) { $draft in
            let linkError = draft.kind == .note ? nil : NeuroBit.problem(withLink: draft.url)
            DialogBox(
                store: store, title: editing == nil ? "New NeuroBit" : "Edit NeuroBit", width: 560,
                verb: editing == nil ? "Create" : "Save", canSave: (try? Title(draft.title)) != nil && linkError == nil
            ) {
                let kind: NeuroBit.Kind =
                    editing?.kind
                    ?? (draft.kind == .media ? .media(.plan, rating: nil) : draft.kind == .note ? .note : .document)
                let bit = NeuroBit(
                    id: draft.id, title: trimmed(draft.title), kind: kind,
                    url: draft.kind == .note ? "" : trimmed(draft.url),
                    body: trimmed(draft.body), topics: draft.topics,
                    version: editing?.version ?? 0)
                let refusal = await store.change { (repository, _) async throws(ServerRefusal) in
                    if editing == nil { try await repository.create(bit) } else { try await repository.save(bit) }
                }
                if refusal == nil { store.choose(bit.id) }
                return refusal
            } content: { submit in
                if editing == nil {
                    FormRow(
                        label: "Kind",
                        hint: draft.kind == .media
                            ? "Media is a video, podcast, course or book. The kind cannot change later."
                            : draft.kind == .note
                                ? "A Note is your own thinking. The kind cannot change later."
                                : "A Document is something to refer to. The kind cannot change later."
                    ) {
                        SegmentedControl(
                            segments: KindName.allCases.map { ($0, $0.rawValue) }, chosen: draft.kind, size: .form,
                            name: "Kind"
                        ) { draft.kind = $0 }
                    }
                }
                FormRow(label: "Title", error: Title.problem(with: draft.title)) {
                    Field(
                        name: "Title", text: $draft.title, prompt: draft.kind.titlePrompt,
                        isInvalid: Title.problem(with: draft.title) != nil, startsFocused: true, submit: submit)
                }
                if draft.kind != .note {
                    FormRow(label: "Link", error: linkError) {
                        Field(
                            name: "Link", text: $draft.url, prompt: "Optional", isInvalid: linkError != nil,
                            submit: submit)
                    }
                }
                TopicsRow(store: store, topics: $draft.topics)
                FormRow(label: "Text") {
                    TextArea(name: "Text", text: $draft.body, prompt: draft.kind.textPrompt, lines: 5, fills: true)
                        .frame(height: 130)
                }
            }
        }
    }
}

private struct PersonForm: View {
    let store: AppStore
    let editing: Person?
    let name: String
    private struct Draft: Equatable { var name: String, note: String, topics: [RecordID<Topic>], id = RecordID<Person>() }
    var body: some View {
        FormDraft(store, Draft(name: editing?.name ?? name, note: editing?.note ?? "", topics: editing?.topics ?? [])) { $draft in
            DialogBox(
                store: store, title: editing == nil ? "New person" : "Edit person",
                verb: editing == nil ? "Create" : "Save", canSave: !trimmed(draft.name).isEmpty
            ) {
                let person = Person(
                    id: editing?.id ?? draft.id, name: trimmed(draft.name), note: trimmed(draft.note),
                    topics: draft.topics, version: editing?.version ?? 0)
                let refusal = await store.change { (repository, _) async throws(ServerRefusal) in
                    if editing == nil { try await repository.create(person) } else { try await repository.save(person) }
                }
                if refusal == nil { store.selectedPerson = person.id }
                return refusal
            } content: { submit in
                FormRow(label: "Name") {
                    Field(name: "Name", text: $draft.name, prompt: "Anika", startsFocused: true, submit: submit)
                }
                FormRow(label: "Note") {
                    Field(name: "Note", text: $draft.note, prompt: "Who they are to you (optional)", submit: submit)
                }
                TopicsRow(store: store, topics: $draft.topics)
            }
        }
    }
}

private struct NotableForm: View {
    @Environment(\.theme) private var theme
    let store: AppStore
    let item: Notable.Item
    let title: String
    let existing: Notable?
    var body: some View {
        FormDraft(store, existing?.note ?? "") { $note in
            let isTooLong = trimmed(note).count > Notable.maxNote
            DialogBox(
                store: store, title: existing == nil ? "Mark notable" : "Edit note", width: 480,
                verb: existing == nil ? "Mark" : "Save", canSave: !isTooLong
            ) {
                await store.change { (repository, today) async throws(ServerRefusal) in
                    if let existing {
                        try await repository.setNote(trimmed(note), of: existing.id)
                    } else {
                        try await repository.mark(Notable(item: item, title: title, markedOn: today, note: trimmed(note)))
                    }
                }
            } content: { submit in
                VStack(alignment: .leading, spacing: 14) {
                    Text(title).type(16, 650).lineLimit(2)
                    if existing == nil {
                        Text("Joins \(String(store.today.year))’s Remembrance.").foregroundStyle(theme.text2)
                    }
                }
                FormRow(
                    label: "Why", hint: "\(trimmed(note).count) of \(Notable.maxNote) characters",
                    error: isTooLong ? "\(trimmed(note).count) of \(Notable.maxNote) characters" : nil
                ) {
                    Field(
                        name: "Why", text: $note, prompt: "Why it mattered (optional)", isInvalid: isTooLong,
                        startsFocused: true, submit: submit)
                }
            }
        }
    }
}
