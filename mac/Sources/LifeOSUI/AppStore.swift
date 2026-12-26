import CoreGraphics
import Foundation
import LifeOSDomain
import Observation

/// The app's application service: it knows which screen is open, loads what
/// the screen shows, passes what the user does to the domain and the server,
/// and keeps what is typed but not saved.
@Observable @MainActor
public final class AppStore {
    enum Zone: String, CaseIterable {
        case focus = "Focus Zone", alignment = "Alignment Zone", cycles = "Cycles", knowledge = "Knowledge"
    }
    enum Place: Hashable {
        case day(Day), week(Day), duoCycle, year(Int), annualReview(Int)
        /// Over a DuoCycle that is over, or `nil` for the present.
        case trackers(RecordID<DuoCycle>? = nil)
        case overview, aspiration(RecordID<LifeAspiration>)
        /// From Day, the way back leads to Day.
        case principles(isFromDay: Bool = false)
        case topics, topic(RecordID<Topic>), neuroBits, people, remembrance(Int)

        var zone: Zone {
            switch self {
            case .day: .focus
            case .week, .duoCycle, .year, .annualReview, .trackers: .cycles
            case .overview, .aspiration, .principles: .alignment
            case .topics, .topic, .neuroBits, .people, .remembrance: .knowledge
            }
        }
    }
    /// A Goal, Project, or Routine, most often in the tree of a Life Aspiration.
    enum Node: Hashable {
        case goal(RecordID<Goal>), project(RecordID<Project>), routine(RecordID<Routine>)
        var uuid: UUID {
            switch self {
            case .goal(let id): id.uuid
            case .project(let id): id.uuid
            case .routine(let id): id.uuid
            }
        }
    }
    /// What is typed into a Number Tracker on one day, until it is stored.
    private struct NumberKey: Hashable { let day: Day, tracker: RecordID<Tracker> }
    private struct TypedNumber { var text: String, error: String? }
    /// Typed text that only its own button or Return saves.
    struct KeptText { let name: String, value: Any, isTyped: Bool }
    /// A record that holds what is typed until it is stored.
    enum Writing: Hashable { case day(Day), week(Day), duoCycle(RecordID<DuoCycle>), annualReview(Int) }
    /// Text whose save can be refused.
    enum TypedText: Equatable { case newAction, newTopic, form, kept(String), record(Writing), action(RecordID<Action>) }
    struct Failure {
        let subject: UUID?, message: String
        /// The failure goes once this text changes.
        var text: TypedText?
    }
    /// What a key or a search asked for. It waits for the view that does it, which may not be on screen yet.
    enum KeyRequest: Equatable { case search, newAction, actionList, actionMenu(RecordID<Action>), moveSelected, newInteraction(RecordID<Person>), nextFocus, pastDuoCycle(RecordID<DuoCycle>) }
    /// What ⌘Z takes back at once.
    private enum Step {
        struct Part {
            /// As it was before the change.
            let action: Action
            let back: [ActionChange]
        }
        /// A saved change to an Action. `entry` is the day whose star the change could take or give, as it was before.
        case action(Part, entry: DailyEntry? = nil)
        /// One change that several Actions got at once, and what each was before.
        case together([ActionBefore], inEndOfDay: Bool)
        /// The value that a Tracker had on a day, if any, before another took its place.
        case value(TrackedValue?, Tracker, Day)
        /// A dropped Goal or Project, and what brings it back with all that went along.
        case drop(Dropped, Node)
        /// A DuoCycle that was removed, all of it.
        case removal(DuoCycle)
        /// A Life Aspiration as it was before it was made inactive or active.
        case activity(LifeAspiration)
    }
    /// Says where something went that left its place.
    struct Notice {
        let text: String, canUndo: Bool
        /// What was done was about a Person, so it may be an interaction to write down.
        var toLog: Interaction?
    }
    typealias Work = (any LifeOSRepository, Day) async throws(ServerRefusal) -> Void

    private let repository: any LifeOSRepository
    private let clock: () -> Day
    private let saveTheme: (Theme) -> Void
    private let reminding: Reminding?
    private let saveExtensions: (Set<Extension>) -> Void
    let backups: (any BackupKeeper)?
    /// Whether you get a reminder at the time of each Action.
    public private(set) var isReminding: Bool
    /// Reminders are on, and macOS does not show them.
    private(set) var isReminderBlocked = false
    @ObservationIgnored private var wantedReminders: [Reminder]?
    @ObservationIgnored private var lastReplacing: Task<Void, Never>?
    @ObservationIgnored private var ticks = 0
    private var generation = 0
    @ObservationIgnored private var newestLoad: Task<Void, Never>?
    /// The load of the screen that was opened last.
    @ObservationIgnored private(set) var opening: Task<Void, Never>?
    private var failedPings = 0
    private var lastPlace: [Zone: Place] = [:]
    /// The week that Week showed last. A new day starts at its own week again.
    private var lastWeek: Day?

    private(set) var today: Day
    private(set) var place: Place

    private(set) var life: LifeData?
    private(set) var pillars: PillarsAndPurpose?
    private(set) var principles: GuidingPrinciples?
    private(set) var completedReviews: Set<Day> = []
    private(set) var trackerWeeks: TrackerWeeks?
    private(set) var knowledge: KnowledgeData?
    private var daySnapshot: DaySnapshot?
    private var weekSnapshot: WeekSnapshot?
    /// The week whose review shows beside the open one. Most often that is the same week.
    private var reviewSnapshot: WeekSnapshot?
    private var yearSnapshot: YearSnapshot?

    private(set) var isUnreachable = false
    /// Why the open screen could not be loaded.
    private(set) var loadFailure: String?
    /// What went wrong with the last change, and which record it was about.
    private(set) var failure: Failure?
    /// Someone else changed what was being saved.
    private(set) var conflict: String?
    private(set) var saving: Set<UUID> = []
    /// Changes to a record whose last change is still being saved.
    @ObservationIgnored private var waiting: [UUID: [CheckedContinuation<Void, Never>]] = [:]
    private var steps: [Step] = []
    /// Goes up with each change that ⌘Z can take back, and each one taken back.
    private(set) var stepNumber = 0
    private(set) var notice: Notice?
    private var noticeTime: Task<Void, Never>?

    /// How a backup or a restore goes. It is about all of LifeOS, so every screen shows it.
    struct BackupState: Equatable { let text: String, isProblem: Bool }
    private(set) var backupState: BackupState?
    @ObservationIgnored private var backupStateTime: Task<Void, Never>?
    @ObservationIgnored private var isBackingUp = false

    private(set) var theme: Theme
    /// The extensions that are on.
    private(set) var extensions: Set<Extension>
    private(set) var hint: ShortcutHint?
    @ObservationIgnored private var hintTime: Task<Void, Never>?
    /// When each command last had its hint.
    @ObservationIgnored private var taught: [PaletteCommand.ID: TimeInterval] = [:]
    private(set) var selected: ActionSelection?
    /// The selected Action. Of several, the one that the keyboard is on.
    var selection: RecordID<Action>? {
        get { selected?.lead }
        set { selected = newValue.map(ActionSelection.init) }
    }
    var node: Node?
    private(set) var selectedBit: RecordID<NeuroBit>?
    var selectedPerson: RecordID<Person>?
    private(set) var bitFilter = NeuroBit.Filter.all
    /// What is looked for. While there is something, what was found takes the place of the screen.
    var search = "" { didSet { if search != oldValue { look() } } }
    var isSearching: Bool { !search.allSatisfy(\.isWhitespace) }
    /// It stays until the server has found what is typed now.
    private(set) var found: SearchResult?
    private(set) var searchFailure: String?
    @ObservationIgnored private(set) var looking: Task<Void, Never>?
    /// What is typed as the title of a new Topic, in the picker with this name.
    struct NewTopic: Equatable {
        let picker: String
        var title = ""
        /// Sent again after a lost answer, it makes the same Topic.
        let id = RecordID<Topic>()
        var hasTitle: Bool { !title.allSatisfy(\.isWhitespace) }
    }
    var newTopic: NewTopic? { didSet { if newTopic != oldValue { textChanged(.newTopic) } } }
    /// A title that a form would lose if it were saved now.
    var isNamingTopic: Bool { newTopic?.hasTitle == true }
    var dialog: Dialog? {
        didSet {
            newTopic = nil
            if dialog != nil { dialogNumber += 1 }
            (isFormTyped, isAskingToDiscard) = (dialog?.startsTyped ?? false, false)
            textChanged(.form)
            if oldValue != nil, dialog == nil { returnToList() }
        }
    }
    /// Tells a form from the one before it, which may still be fading out with its text.
    private(set) var dialogNumber = 0
    /// The open form has something in it that is not saved.
    private var isFormTyped = false
    /// The open form asks whether to throw that away.
    private(set) var isAskingToDiscard = false
    private(set) var panels: [Panel] = [] {
        // A list of choices takes no keyboard, so there is none to give back.
        didSet {
            if panels.isEmpty, !oldValue.isEmpty, dialog == nil { newTopic = nil }
            if panels.isEmpty, !cycleNotes.unsavedKeys.isEmpty { saveText(on: cycleNotes.unsavedKeys.map(Writing.duoCycle)) }
            guard let closed = oldValue.lazy.compactMap(\.action).first, !panels.contains(where: { $0.action == closed }) else { return }
            returnToList()
            Task { await saveTyped(in: closed) }
        }
    }
    /// The panel takes the place of the fields in the footer, so each time what is typed goes from one to the other.
    var isEndOfDayOpen = false { didSet { if isEndOfDayOpen != oldValue { saveOpenText() } } }
    private(set) var isReviewOpen = false
    /// Only the work shows, without what is around it. It is not remembered, so the app never opens with its navigation missing.
    var isZen = false {
        // The footer of Day goes away with what is typed in it.
        didSet { if isZen, !oldValue { saveOpenText() } }
    }
    /// What is typed in the open palette. `nil` is closed, so no second flag can disagree with it.
    var palette: Palette?
    struct Palette {
        let id = UUID()
        /// What a command asked for. `nil` while there is a command to choose.
        var question: Question?
        /// The answers that a question looks up, once they are there.
        var lookedUp: Result<[PaletteCommand], BackupRefusal>?
        var text = "" { didSet { if text != oldValue { (highlighted, isSubmitted) = (nil, false) } } }
        /// Return came, and nothing was there to run.
        var isSubmitted = false
        /// The row that the arrow keys went to. Typing goes back to the best match.
        var highlighted: PaletteCommand.ID?
        var isTyped: Bool { !text.allSatisfy(\.isWhitespace) }
    }
    /// What gets the keyboard back when the palette closes.
    @ObservationIgnored private(set) var paletteKeyboard: KeyboardPlace?
    private(set) var keyRequest: KeyRequest?

    var draftTitle = "" {
        didSet {
            guard draftTitle != oldValue else { return }
            if draftTitle.isEmpty { keptTitle = "" }
            newActionChanged()
        }
    }
    /// The start of the title whose words all stay in it.
    private var keptTitle = ""
    /// What adding would make of the title.
    var writtenAction: WrittenAction { WrittenAction(draftTitle, keeping: keptTitle, today: today) }
    /// Leaves the day, the time, and the deadline that were read in the title.
    func keepTitle() { keptTitle = draftTitle }
    var draftPriority = Priority.p2 { didSet { newActionChanged() } }
    var draftProject: RecordID<Project>? { didSet { newActionChanged() } }
    var draftNeuroBit: RecordID<NeuroBit>? { didSet { newActionChanged() } }
    var draftPerson: RecordID<Person>? { didSet { newActionChanged() } }
    private var reflections = Drafts<DailyEntry>()
    private var weeklyNotes = Drafts<WeeklyReview>()
    private var cycleNotes = Drafts<DuoCycleReview>()
    private var annualTexts = Drafts<AnnualReview>()
    private var typedNumbers: [NumberKey: TypedNumber] = [:]
    private var actionDrafts: [RecordID<Action>: ActionDraft] = [:]
    private(set) var kept: [String: KeptText] = [:]
    /// The last save of a record with a version. The next one waits for it, so that both have the newest version.
    private var recordSave: Task<Void, Never>?
    /// How many of those have not ended.
    private var turns = 0
    /// A review is being completed, so its text takes no more typing.
    private(set) var isCompleting = false
    /// The server was away when text should have been saved.
    private var textWaitsForServer = false
    /// What was saved a moment ago.
    private var savedText: Writing?
    private var savedSign: Task<Void, Never>?
    private(set) var unmarked: Notable?

    public init(
        repository: any LifeOSRepository, theme: Theme = .dark, saveTheme: @escaping (Theme) -> Void = { _ in },
        extensions: Set<Extension> = [], saveExtensions: @escaping (Set<Extension>) -> Void = { _ in },
        reminding: Reminding? = nil, backups: (any BackupKeeper)? = nil, clock: @escaping () -> Day
    ) {
        (self.repository, self.clock, self.theme, self.saveTheme) = (repository, clock, theme, saveTheme)
        (self.extensions, self.saveExtensions) = (extensions, saveExtensions)
        (self.reminding, isReminding, self.backups) = (reminding, reminding?.isOn ?? false, backups)
        let now = clock()
        today = now
        place = .day(now)
    }

    // MARK: What is open

    /// The open day, or today on any other screen.
    var day: Day { if case .day(let day) = place { day } else { today } }
    var snapshot: DaySnapshot? { daySnapshot?.day == day ? daySnapshot : nil }
    var plan: DayPlan? { snapshot.map(DayPlan.init) }
    var week: WeekSnapshot? { if case .week(let monday) = place, weekSnapshot?.monday == monday { weekSnapshot } else { nil } }
    /// The week that the review in the footer looks back on.
    var reviewed: WeekSnapshot? { if case .week(let monday) = openText, reviewSnapshot?.monday == monday { reviewSnapshot } else { nil } }
    var year: YearSnapshot? {
        switch place {
        case .year(let year), .annualReview(let year): yearSnapshot?.review.year == year ? yearSnapshot : nil
        default: nil
        }
    }

    func go(_ place: Place) {
        closeEverything()
        guard place != self.place else { return }
        saveOpenText()
        // Undo works where its effect can be seen.
        if case .day = place { notice = nil } else { forgetSteps() }
        // A look at the principles from Day does not move the Alignment Zone from where it was left.
        if self.place != .principles(isFromDay: true) { lastPlace[self.place.zone] = self.place }
        if case .week(let monday) = self.place { lastWeek = monday }
        self.place = place
        (selection, node, failure, conflict, loadFailure, unmarked, keyRequest) = (nil, nil, nil, nil, nil, nil, nil)
        opening = Task { await load() }
    }
    func open(_ day: Day) { go(.day(day)) }
    /// Week, at the week of the open day, or else where it was left. From Week itself, at this week.
    func openWeek() {
        switch place {
        case .day(let day) where day != today: go(.week(day.monday))
        case .week: go(.week(today.monday))
        default: go(.week(lastWeek ?? today.monday))
        }
    }
    /// Shows `day` in Day, or its week in Week.
    func goTo(_ day: Day) { if case .week = place { go(.week(day.monday)) } else { go(.day(day)) } }
    func open(_ goal: Goal) { open(.goal(goal.id), of: goal.aspiration) }
    /// Opens the page of a Life Aspiration, with something of its tree selected.
    func open(_ node: Node, of aspiration: RecordID<LifeAspiration>) {
        go(.aspiration(aspiration))
        self.node = node
    }
    func open(_ bit: RecordID<NeuroBit>) {
        go(.neuroBits)
        choose(bit)
    }
    /// Shows `bit` in the side panel. A filter that hides it goes back to All.
    func choose(_ bit: RecordID<NeuroBit>) {
        if knowledge?.neuroBits(in: bitFilter).contains(where: { $0.id == bit }) != true { bitFilter = .all }
        selectedBit = bit
    }
    func filterNeuroBits(_ filter: NeuroBit.Filter) {
        bitFilter = filter
        selectedBit = knowledge?.shown(selectedBit, in: filter)
    }
    func open(_ person: RecordID<Person>) {
        go(.people)
        selectedPerson = person
    }
    func open(_ zone: Zone) {
        guard zone != place.zone else { return closeEverything() }
        switch zone {
        case .focus: go(.day(today))
        case .cycles: go(lastPlace[.cycles] ?? .week(today.monday))
        case .alignment: go(lastPlace[.alignment] ?? .overview)
        case .knowledge: go(lastPlace[.knowledge] ?? .topics)
        }
    }

    func switchTheme() {
        theme = theme.isDark ? .light : .dark
        saveTheme(theme)
    }

    func turn(_ item: Extension, on isOn: Bool) {
        if isOn { extensions.insert(item) } else { extensions.remove(item) }
        saveExtensions(extensions)
        if !extensions.contains(.shortcutHints) { hint = nil }
    }
    /// Shows the keys of a command. The same ones do not come back for ten minutes, or ticking off ten Actions shows them ten times.
    func teach(_ id: PaletteCommand.ID, now: TimeInterval = ProcessInfo.processInfo.systemUptime) {
        guard extensions.contains(.shortcutHints), let command = command(id, in: nil), let shortcut = command.shortcut,
            taught[id].map({ now - $0 >= ShortcutHint.pause }) ?? true
        else { return }
        taught[id] = now
        hint = ShortcutHint(text: "Next time: \(shortcut.text) \(shortcut.does)")
        hintTime?.cancel()
        hintTime = Task {
            try? await Task.sleep(for: .seconds(ShortcutHint.shows))
            if !Task.isCancelled { hint = nil }
        }
    }

    /// The day that a new Action is for: the open day, or the first day of the open week, unless that has passed.
    var dayToPlan: Day {
        switch place {
        case .day(let day), .week(let day): max(day, today)
        default: today
        }
    }
    /// Opens Day with the New Action field ready for `project`.
    func planAction(for project: Project? = nil) {
        go(.day(dayToPlan))
        draftProject = project?.id
        keyRequest = .newAction
    }
    /// Goes on with the New Action that is being typed.
    func linkNewAction(to project: RecordID<Project>?) {
        draftProject = project
        keyRequest = .newAction
    }
    /// An Action can only be for an active Project.
    func activate(_ project: Project, then choose: (RecordID<Project>) -> Void) async {
        let refusal = await change(project.id.uuid) { (repository, _) async throws(ServerRefusal) in
            try await repository.set(.active, of: project.id)
        }
        if let refusal { refuse(refusal.message, typedIn: .newAction) } else { choose(project.id) }
    }
    /// Opens Day with an Action ready that puts `bit` to use. It starts with the name of `bit`, unless something is typed.
    func planAction(using bit: NeuroBit) {
        planAction()
        let named = life?.neuroBits.first { $0.id == draftNeuroBit }?.title
        if draftTitle.allSatisfy(\.isWhitespace) || draftTitle == named {
            draftTitle = bit.title
            keepTitle()
        }
        draftNeuroBit = bit.id
    }
    /// Opens Day with an Action ready that is about `person`.
    func planAction(about person: RecordID<Person>) {
        planAction()
        draftPerson = person
    }
    func plan(_ goal: Goal, by step: NextStep) {
        switch step {
        case .addAction(let project): planAction(for: project)
        case .activate(let project):
            Task {
                let refusal = await change(project.id.uuid) { (repository, _) async throws(ServerRefusal) in
                    try await repository.set(.active, of: project.id)
                }
                if refusal == nil { say("“\(project.title)” is active", canUndo: false) }
            }
        case .resume(let routine):
            Task {
                let refusal = await change(routine.id.uuid) { (repository, _) async throws(ServerRefusal) in
                    try await repository.set(.active, of: routine.id)
                }
                if refusal == nil { say("“\(routine.title)” is active", canUndo: false) }
            }
        case .setDays(let routine):
            closePanels()
            dialog = .routine(goal, editing: routine)
        case .addProject:
            closePanels()
            dialog = .project(goal, editing: nil)
        }
    }

    /// Whether `year` still needs a focus that can be of use. The first year has no review before it.
    func canSetFocus(for year: Int) -> Bool { self.year?.focus.isEmpty == true && year >= today.year && year > 1 }
    /// Opens the review of the year before `year`, which is where its focus is written.
    func setFocus(for year: Int) {
        go(.annualReview(year - 1))
        keyRequest = .nextFocus
    }

    /// Puts the keyboard in the search field, from any screen.
    func startSearch() {
        let started = search
        open(.knowledge)
        (search, keyRequest) = (started, .search)
    }
    private func look() {
        looking?.cancel()
        guard isSearching else {
            (looking, found, searchFailure) = (nil, nil, nil)
            return
        }
        let query = search
        looking = Task {
            var result: SearchResult?, failure: String?
            do throws(ServerRefusal) { result = try await repository.search(query) } catch { failure = error.message }
            // Something else is typed by now.
            guard !Task.isCancelled else { return }
            (found, searchFailure) = (result ?? found, failure)
        }
    }
    /// Waits for what is typed to be found.
    func openFirstFound() async {
        let query = search
        await looking?.value
        guard search == query, searchFailure == nil, let first = found?.hits.first else { return }
        open(first)
    }
    func open(_ hit: SearchResult.Hit) {
        switch hit.item {
        case .topic(let topic): go(.topic(topic))
        case .neuroBit(let bit): open(bit)
        case .person(let person), .interaction(_, let person, _): open(person)
        case .lifeAspiration(let aspiration, _): go(.aspiration(aspiration))
        case .goal(let goal, let aspiration, _): open(.goal(goal), of: aspiration)
        case .project(let project, let aspiration, _): open(.project(project), of: aspiration)
        case .action(let action):
            open(action)
        case .reflection(let day):
            open(day)
            isEndOfDayOpen = true
        case .weeklyReview(let monday):
            go(.week(monday))
            openReview()
        case .duoCycleReview(let cycle, _):
            go(.duoCycle)
            keyRequest = .pastDuoCycle(cycle)
        case .annualReview(let year): go(.annualReview(year))
        }
    }

    /// Opens the day whose list has an Action, with it selected.
    func open(_ action: SearchResult.FoundAction) {
        guard let life else { return }
        open(life.day(listing: action))
        select(action.id)
    }
    /// What the server has of a Project beyond `life`: the Actions done long ago.
    func actions(in project: RecordID<Project>) async -> Result<[Action], ServerRefusal> {
        do { return .success(try await repository.actions(in: project)) } catch { return .failure(error) }
    }

    /// Selects an Action, and gives its list the keyboard.
    func select(_ action: RecordID<Action>?) {
        selection = action
        keyRequest = action == nil ? nil : .actionList
    }
    func isSelected(_ action: Action) -> Bool { selected?.ids.contains(action.id) == true }
    /// The selected Actions in the order of the list, when they are more than one.
    var severalSelected: [Action] {
        guard let selected, selected.isSeveral, let plan else { return [] }
        return plan.actions.filter { selected.ids.contains($0.id) }
    }
    /// ⇧: selects every row from where the selection started to this one.
    func extendSelection(to action: RecordID<Action>) {
        guard var next = selected else { return select(action) }
        next.extend(to: action, in: plan?.actions.map(\.id) ?? [])
        (selected, keyRequest) = (next, .actionList)
    }
    /// ⌘: selects this row too, or takes it out.
    func toggleSelection(of action: RecordID<Action>) {
        guard let selected else { return select(action) }
        self.selected = selected.toggling(action, in: plan?.actions.map(\.id) ?? [])
        keyRequest = .actionList
    }
    /// The list got the keyboard. The selection shows it, so there is always one.
    func listGotKeyboard() { if selection == nil { selection = plan?.actions.first?.id } }
    /// `false` when the selected Action has no menu.
    func openMenuOfSelection() -> Bool {
        guard let action = plan?.actions.first(where: { $0.id == selection }), hasMenu(action) else { return false }
        keyRequest = .actionMenu(action.id)
        return true
    }
    /// An Action of a past day, a dropped one, and a Routine that is still to come can only be read.
    func hasMenu(_ action: Action) -> Bool { !isUnreachable && canPlan(action) }
    func canPlan(_ action: Action) -> Bool { canPlanSelected && !action.isExpected && !action.isDropped }
    /// A past day is a record, so there several can only be completed.
    var canPlanSelected: Bool { day >= today }
    /// Opens the Person, with the cursor where the interaction is written.
    func logInteraction(with person: RecordID<Person>) {
        go(.people)
        selectedPerson = person
        keyRequest = .newInteraction(person)
    }
    /// How full a day is that is still to be planned, such as "3 planned".
    func planned(on day: Day) -> String? { day < today ? nil : life.map { "\($0.plannedCount(on: day)) planned" } }
    func askToMoveSelected() { keyRequest = .moveSelected }
    func completeSelected() async { await changeTogether(severalSelected.map(\.id), .complete(on: min(day, today))) }
    func dropSelected() async { await changeTogether(severalSelected.map(\.id), .drop(on: today)) }
    func didAnswer(_ request: KeyRequest) { if keyRequest == request { keyRequest = nil } }
    /// Something is open over the screen.
    var isScreenCovered: Bool { dialog != nil || !panels.isEmpty || isEndOfDayOpen || palette != nil }
    /// After the Action menu or a dialog, the keyboard goes back to the selected Action.
    private func returnToList() { if case .day = place, selection != nil { keyRequest = .actionList } }

    func show(_ content: Panel.Content, under frame: CGRect) { panels.append(Panel(content: content, anchor: frame)) }
    func closePanel() { _ = panels.popLast() }
    func closePanels() { panels = [] }
    func openReview() { isReviewOpen = true }
    func closeReview() {
        isReviewOpen = false
        saveOpenText()
    }
    private func closeEverything() {
        closePalette()
        if isReviewOpen { closeReview() }
        (panels, dialog, isEndOfDayOpen, search, newTopic) = ([], nil, false, "", nil)
    }
    /// Opens the palette over the screen, **End of day**, or the weekly review. Menus and a form with nothing typed close.
    func togglePalette(in window: ZoomWindow?) {
        guard palette == nil else { return closePalette() }
        // The form takes its fields along.
        paletteKeyboard = window.map { KeyboardPlace(in: $0, isGoing: dialog != nil) }
        (panels, dialog, newTopic) = ([], nil, nil)
        palette = Palette()
        // What closed wants the keyboard back in the list, which now has to wait.
        keyRequest = nil
    }
    func closePalette() {
        guard palette != nil else { return }
        palette = nil
        if paletteKeyboard?.giveBack() != true { returnToList() }
        paletteKeyboard = nil
    }
    /// Escape: closes the topmost thing. `false` when nothing was open.
    func closeTopmost() -> Bool {
        if palette != nil { closePalette() } else if newTopic != nil, !isAskingToDiscard { newTopic = nil } else if !panels.isEmpty { closePanel() } else if dialog != nil { leaveForm() } else if isEndOfDayOpen {
            isEndOfDayOpen = false
        } else if isReviewOpen { closeReview() } else if !search.isEmpty { search = "" } else if selection != nil { selection = nil } else { return false }
        return true
    }

    /// Closes the form, or asks first when that would lose something. Asking a second time goes on with the form.
    private func leaveForm() {
        if isFormTyped || isNamingTopic { isAskingToDiscard.toggle() } else { dialog = nil }
    }
    func keepEditing() { isAskingToDiscard = false }
    /// `false` when a form has to be answered first.
    func mayLeaveForm() -> Bool {
        guard dialog != nil, isFormTyped || isNamingTopic else { return true }
        isAskingToDiscard = true
        return false
    }
    func formChanged(_ number: Int, isTyped: Bool) {
        // A closed form can still report while it fades out.
        guard dialog != nil, number == dialogNumber else { return }
        (isFormTyped, isAskingToDiscard) = (isTyped || dialog?.startsTyped == true, false)
        textChanged(.form)
    }

    // MARK: Loading

    public func load() async { await load(takingTheirs: false) }
    /// Ends once what it asked for, or something newer, is in `life`.
    private func load(takingTheirs: Bool) async {
        generation += 1
        var seen = generation
        let mine = generation, place = place
        let loading = Task { await load(place, as: mine, takingTheirs) }
        newestLoad = loading
        await loading.value
        while seen != generation {
            seen = generation
            await newestLoad?.value
        }
    }
    private func load(_ place: Place, as mine: Int, _ takingTheirs: Bool) async {
        let week: Day =
            switch place {
            case .day(let day): day.monday
            case .week(let monday): monday
            default: today.monday
            }
        do throws(ServerRefusal) {
            try await repository.planRoutines(today: today)
            let life = try await repository.life(today: today, week: week)
            var day: DaySnapshot?, weekly: (open: WeekSnapshot, reviewed: WeekSnapshot)?, yearly: YearSnapshot?
            var known: KnowledgeData?, purpose: PillarsAndPurpose?, page: GuidingPrinciples?
            var reviews: Set<Day>?, weeks: TrackerWeeks?
            switch place {
            case .day(let date): day = try await repository.day(date, in: life)
            case .week(let monday):
                let open = try await repository.week(monday, in: life)
                let reviewed = WeeklyReview.week(with: monday, today: today)
                weekly = (open, reviewed == monday ? open : try await repository.week(reviewed, in: life))
            case .year(let year), .annualReview(let year): yearly = try await repository.year(year, in: life)
            case .duoCycle: if let cycle = life.duoCycle { reviews = try await repository.completedReviews(in: cycle) }
            case .overview: purpose = try await repository.pillars()
            case .principles: page = try await repository.guidingPrinciples()
            case .topics, .topic, .neuroBits, .people, .remembrance: known = try await repository.knowledge()
            case .trackers(let past):
                let cycle = life.pastDuoCycles.first { $0.id == past } ?? life.duoCycle
                weeks = try await repository.trackerWeeks(of: cycle, today: today)
            case .aspiration: break
            }
            // A newer load, or another screen, has taken over.
            guard mine == generation else { return }
            self.life = life
            for review in life.duoCycleReviews.values {
                if takingTheirs { cycleNotes.accept(review) } else { cycleNotes.refresh(review) }
            }
            remind(of: life)
            if let day { show(day, takingTheirs) }
            if let weekly { show(weekly.open, reviewed: weekly.reviewed, takingTheirs) }
            if let yearly { show(yearly, takingTheirs) }
            if let known { show(known) }
            if let purpose { pillars = purpose }
            if let page { principles = page }
            if let reviews { completedReviews = reviews }
            if let weeks { trackerWeeks = weeks }
            (isUnreachable, loadFailure, failedPings) = (false, nil, 0)
            if isSearching { look() }
        } catch {
            guard mine == generation else { return }
            loadFailure = error.message
        }
    }

    // A snapshot with text keeps what is typed but not saved.

    private func show(_ fresh: DaySnapshot, _ takingTheirs: Bool) {
        if takingTheirs { reflections.accept(fresh.entry) } else { reflections.refresh(fresh.entry) }
        if let before = plan, fresh.day == day { selected = DayPlan(fresh).remaining(selected, before: before) }
        daySnapshot = fresh
    }
    private func show(_ fresh: WeekSnapshot, reviewed: WeekSnapshot, _ takingTheirs: Bool) {
        if takingTheirs { weeklyNotes.accept(reviewed.review) } else { weeklyNotes.refresh(reviewed.review) }
        (weekSnapshot, reviewSnapshot) = (fresh, reviewed)
    }
    /// A panel shows what was chosen, not the first in its list: a change to that item can put another first.
    private func show(_ fresh: KnowledgeData) {
        (selectedPerson, selectedBit) = (fresh.shown(selectedPerson), fresh.shown(selectedBit, in: bitFilter))
        knowledge = fresh
    }
    private func show(_ fresh: YearSnapshot, _ takingTheirs: Bool) {
        if takingTheirs { annualTexts.accept(fresh.review) } else { annualTexts.refresh(fresh.review) }
        yearSnapshot = fresh
    }

    /// Asks the server whether it is there, and follows the date. The app
    /// calls this once a second.
    public func tick() async {
        let now = clock()
        if now != today {
            let wasToday = place == .day(today)
            saveOpenText()
            (today, lastWeek) = (now, nil)
            if wasToday { place = .day(now) }
            await load()
            return
        }
        do {
            try await repository.ping()
            let wasGone = isUnreachable || (life == nil && failedPings > 0)
            (isUnreachable, failedPings) = (false, 0)
            if textWaitsForServer {
                textWaitsForServer = false
                saveText(on: unsavedTexts)
                await saveActionDrafts()
            }
            if wasGone { await load() }
            await followReminders()
        } catch {
            // One lost ping is a blip, not an outage.
            failedPings += 1
            if failedPings >= 3 { isUnreachable = true }
        }
    }

    // MARK: Reminders

    /// Whether this app can give reminders at all.
    public var canRemind: Bool { reminding != nil }

    /// Turns reminders on or off. macOS asks for permission the first time they are turned on.
    public func setReminding(_ isOn: Bool) async {
        guard let reminding else { return }
        (isReminding, isReminderBlocked, wantedReminders) = (isOn, false, nil)
        reminding.save(isOn)
        if let life { remind(of: life) }
        await reminders()
        guard isReminding == isOn else { return }
        let blocked = "macOS holds the reminders back. Allow them in System Settings, under Notifications."
        say(isReminderBlocked ? blocked : isOn ? "Reminders are on" : "Reminders are off", canUndo: false)
    }
    /// Ends once the center has the latest ones.
    func reminders() async { await lastReplacing?.value }
    /// One at a time, so that what was asked for last stays.
    private func remind(of life: LifeData) {
        guard let reminding else { return }
        let wanted = isReminding ? Reminder.all(for: life.actions, today: life.today, now: reminding.now()) : []
        // Off since the start, so there is nothing to take back.
        guard wanted != wantedReminders, isReminding || wantedReminders != nil || lastReplacing != nil else { return }
        wantedReminders = wanted
        let before = lastReplacing, isOn = isReminding
        lastReplacing = Task {
            await before?.value
            if isOn {
                let isAllowed = await reminding.center.isAllowed()
                if isReminding { isReminderBlocked = !isAllowed }
            }
            await reminding.center.replace(with: wanted)
        }
    }
    /// Once a minute, for what `lifeos` or Raycast changed while the app is not in front.
    private func followReminders() async {
        ticks += 1
        guard isReminding, ticks.isMultiple(of: 60) else { return }
        if let life = try? await repository.life(today: today, week: today.monday) { remind(of: life) }
    }

    /// Shows what another client stored while the app was in the background.
    /// The app also becomes active when it starts, and the first load is under way then.
    public func becameActive() async {
        if life != nil { await load() }
    }

    /// Takes the server's version of what someone else changed.
    func reload() async {
        conflict = nil
        await load(takingTheirs: true)
    }

    // MARK: Backups

    func backUp() async {
        guard let backups, !isBackingUp else { return }
        isBackingUp = true
        defer { isBackingUp = false }
        // Most take about a second.
        show(BackupState(text: "Backing up…", isProblem: false), for: nil)
        do throws(BackupRefusal) {
            show(BackupState(text: "Backed up at \(try await backups.backUp().time.text)", isProblem: false), for: .seconds(5))
        } catch { show(BackupState(text: "Not backed up. \(error.reason)", isProblem: true), for: .seconds(10)) }
    }
    /// The menu bar program asks whether to go on, on top of this app. If so, it quits this app as ⌘Q does, which saves what is
    /// typed, and opens it again. So only a restore that changed nothing has something to say here.
    func restore(_ backup: Backup) async {
        guard let backups else { return }
        do throws(BackupRefusal) {
            guard try await backups.restore(backup.id) == .back else { return }
            // Only an app that is not the installed one gets here.
            forgetSteps()
            await load()
        } catch { show(BackupState(text: "Not restored. \(error.reason)", isProblem: true), for: .seconds(10)) }
    }
    private func show(_ state: BackupState, for time: Duration?) {
        backupState = state
        backupStateTime?.cancel()
        backupStateTime = time.map { time in
            Task {
                try? await Task.sleep(for: time)
                if !Task.isCancelled { backupState = nil }
            }
        }
    }

    // MARK: Changing

    /// Saves, then loads the screen again. Returns what the server refused.
    @discardableResult
    func change(_ subject: UUID? = nil, _ work: Work) async -> ServerRefusal? {
        let refusal = await save(subject, work)
        // Undo would now take back something before the last change.
        if refusal == nil { forgetSteps() }
        return refusal
    }

    /// `work` waits for the change to the same record before it, and then finds that one's result in `life`.
    @discardableResult
    private func save(_ subject: UUID?, _ work: Work) async -> ServerRefusal? {
        if let subject { while !saving.insert(subject).inserted { await end(of: subject) } }
        defer {
            if let subject {
                saving.remove(subject)
                waiting.removeValue(forKey: subject)?.forEach { $0.resume() }
            }
        }
        failure = nil
        do throws(ServerRefusal) { try await work(repository, today) } catch {
            if error.reason == .changedElsewhere {
                conflict = error.message
            } else {
                failure = Failure(subject: subject, message: error.message)
                await load()
            }
            return error
        }
        await load()
        return nil
    }

    private func end(of subject: UUID) async {
        await withCheckedContinuation { waiting[subject, default: []].append($0) }
    }

    func refuse(_ message: String, about subject: UUID? = nil, typedIn text: TypedText? = nil) {
        failure = Failure(subject: subject, message: message, text: text)
    }
    func isRefused(_ text: TypedText) -> Bool { failure?.text == text }
    /// Takes back what was said about `text`, unless it still has a `problem`.
    private func textChanged(_ text: TypedText, problem: String? = nil) {
        guard isRefused(text) else { return }
        failure = problem.map { Failure(subject: nil, message: $0, text: text) }
    }
    private func newActionChanged() { textChanged(.newAction, problem: Title.problem(with: writtenAction.title)) }

    /// Makes the Topic that was typed, and chooses it. One that is there already is only chosen.
    func addTopic(choose: (RecordID<Topic>) -> Void) async {
        guard let new = newTopic, !saving.contains(new.id.uuid) else { return }
        guard new.hasTitle else { return newTopic = nil }
        let topic = life?.topics.named(new.title) ?? Topic(id: new.id, title: new.title.trimmingCharacters(in: .whitespacesAndNewlines))
        if topic.id == new.id {
            let refusal = await change(new.id.uuid) { (repository, _) async throws(ServerRefusal) in try await repository.create(topic) }
            if let refusal { return refuse(refusal.message, about: new.id.uuid, typedIn: .newTopic) }
        }
        // The form may be gone by now, or another title typed.
        guard newTopic == new else { return }
        newTopic = nil
        choose(topic.id)
    }

    func addAction() async {
        failure = nil
        let written = writtenAction, doDate = written.day ?? day
        let title: Title
        do { title = try Title(written.title) } catch { return refuse(error.reason, typedIn: .newAction) }
        forgetTyping()
        var details = Action.Details()
        details.person = draftPerson
        details.deadline = written.deadline
        let action = Action(
            title: title, doDate: doDate, priority: draftPriority, link: draftProject.map { .project($0) } ?? .none,
            neuroBit: draftNeuroBit, time: written.time, details: details)
        let refusal = await save(action.id.uuid) { (repository, _) async throws(ServerRefusal) in
            try await repository.create(action)
        }
        if let refusal {
            // Its Action has no row yet, so the header says it.
            refuse(refusal.message, typedIn: .newAction)
        } else {
            clearNewAction()
            // Nothing is deleted. The Action goes where every dropped one goes.
            remember(.action(.init(action: action, back: [.drop(on: today)])))
            // It has no row on the open day.
            if doDate != day { say("Added to \(name(of: doDate))", canUndo: true) }
        }
    }

    private func clearNewAction() { (draftTitle, draftPriority, draftProject, draftNeuroBit, draftPerson) = ("", .p2, nil, nil, nil) }
    /// Opens New Routine with what New Action says. That stays typed until the Routine is there.
    func makeRoutine(_ written: WrittenRoutine) {
        closePanels()
        dialog = .routine(nil, editing: nil, title: written.title, days: written.days) { [weak self] routine in
            guard let self else { return }
            clearNewAction()
            keyRequest = .newAction
            // It may have no row on the open day.
            say("Routine added, \(routine.days.summary)", canUndo: false)
        }
    }

    /// Adds the next Action of `project` from the weekly review, which stays open.
    func addAction(_ title: Title, on day: Day, at time: TimeOfDay?, by deadline: Day?, to project: Project) async -> ServerRefusal? {
        var details = Action.Details()
        details.deadline = deadline
        let action = Action(title: title, doDate: day, priority: .p2, link: .project(project.id), time: time, details: details)
        return await change(action.id.uuid) { (repository, _) async throws(ServerRefusal) in try await repository.create(action) }
    }

    /// Changes an Action, so that ⌘Z can take it back. What is typed in its menu is saved first.
    @discardableResult
    func apply(_ change: ActionChange, to id: RecordID<Action>) async -> ServerRefusal? {
        if let refusal = await saveTyped(in: id) { return refusal }
        // Taking its star changes the day, which may be being saved.
        guard change.leavesDay else { return await applyNow(change, to: id) }
        var refusal: ServerRefusal?
        await inTurn { [self] in refusal = await applyNow(change, to: id) }.value
        return refusal
    }
    private func applyNow(_ change: ActionChange, to id: RecordID<Action>) async -> ServerRefusal? {
        forgetTyping()
        var step: Step?
        let refusal = await save(id.uuid) { (repository, today) async throws(ServerRefusal) in
            guard let life, let action = life.actions.first(where: { $0.id == id }) else { return }
            let entry =
                change.canTakeStar(of: action, today: today) ? try await repository.day(action.doDate, in: life).entry : nil
            try await repository.apply(change, to: action, today: today)
            let back = change.undone(for: action)
            if !back.isEmpty { step = .action(.init(action: action, back: back), entry: entry) }
            // What is typed for that day goes over the entry without the star, also when another screen is open by now.
            if let entry, entry.isStarred(id), let now = try? await repository.day(entry.date, in: life).entry { didStore(now) }
        }
        guard refusal == nil, let step else { return refusal }
        remember(step)
        let toLog = interaction(from: change, to: id)
        switch change {
        case .move(let day): say("Moved to \(name(of: day))", canUndo: true)
        case .drop: say("Dropped", canUndo: true)
        // It is on that day now, not on this one.
        case .complete(let past) where past < day:
            say(past == today ? "Done today. It is in today’s list." : "Done on \(name(of: past))", canUndo: true, toLog: toLog)
        case .complete where toLog != nil: say("Done", canUndo: true, toLog: toLog)
        case .wait(since: .some):
            let whom = life.flatMap { life in life.actions.first { $0.id == id }.flatMap(life.person) }
            say(whom.map { "Waiting on \($0.name)" } ?? "Waiting", canUndo: true)
        default: notice = nil
        }
        return nil
    }

    /// What there is to write down once an Action about a Person is done. It starts with the title.
    private func interaction(from change: ActionChange, to id: RecordID<Action>) -> Interaction? {
        guard case .complete(let day) = change, let action = life?.actions.first(where: { $0.id == id }),
            let person = life?.person(of: action)
        else { return nil }
        return Interaction(person: person.id, on: day, note: action.title.text)
    }
    /// Opens the Person with `interaction` ready to add. What is already typed there stays.
    func log(_ interaction: Interaction) {
        guard let person = life?.people.first(where: { $0.id == interaction.person }) else { return }
        notice = nil
        open(person.id)
        let key = InteractionDraft.name(for: person) + person.id.text
        guard kept[key]?.isTyped != true else { return }
        let draft = InteractionDraft(date: interaction.on == today ? nil : interaction.on.iso, note: interaction.note)
        keep(.init(name: InteractionDraft.name(for: person), value: draft, isTyped: true), as: key)
    }

    /// Completes, reopens, or restores. On a past day, it is about that day.
    /// Does nothing while the last change saves.
    func toggleDone(_ action: Action) async {
        guard !saving.contains(action.id.uuid) else { return }
        let day = min(day, today)
        await apply(action.isDropped || action.isDone(by: day) ? .reopen : .complete(on: day), to: action.id)
    }

    func move(_ action: Action, to day: Day) async {
        closePanels()
        await apply(.move(to: day), to: action.id)
    }

    /// Moves, completes, or drops several Actions, as one change to take back. The ones that it is not for stay.
    func changeTogether(_ ids: [RecordID<Action>], _ change: SharedChange) async {
        closePanels()
        for id in ids { await saveTyped(in: id) }
        await inTurn { [self] in await changeTogetherNow(ids, change) }.value
    }
    private func changeTogetherNow(_ ids: [RecordID<Action>], _ change: SharedChange) async {
        forgetTyping()
        var before: [ActionBefore] = [], stay: [Action] = []
        let shown = plan, first = shown?.actions.first { ids.contains($0.id) }?.id
        let wasSelected = selection.map(ids.contains) == true
        let refusal = await save(UUID()) { (repository, today) async throws(ServerRefusal) in
            guard let life else { return }
            let split = life.split(ids, by: change)
            stay = split.stay
            guard !split.go.isEmpty else { return }
            before = try await repository.change(split.go.map(\.id), change, today: today)
            await followStars(of: before, repository)
        }
        if let refusal { return refuse(refusal.message) }
        if !before.isEmpty {
            remember(.together(before, inEndOfDay: isEndOfDayOpen))
            say(summary(of: change, count: before.count), canUndo: true)
            if wasSelected, let shown, let plan { selection = plan.selection(first, before: shown) }
        }
        if !stay.isEmpty {
            selected = ActionSelection(stay.map(\.id))
            let (one, many) = ("1 stays, because its Routine has", "\(stay.count) stay, because their Routines have")
            refuse("\(stay.count == 1 ? one : many) an Action that day.")
        }
    }
    private func summary(of change: SharedChange, count: Int) -> String {
        switch change {
        case .move(let to): "Moved \(count) to \(name(of: to))"
        case .drop: "Dropped \(count)"
        case .complete(let on) where on < day && on == today:
            "\(count) done today. \(count == 1 ? "It is" : "They are") in today’s list."
        case .complete(let on): "\(count) done\(on == today ? "" : " on \(name(of: on))")"
        }
    }
    /// What is typed for a day goes over its entry as it is now, without or with the stars that changed.
    private func followStars(of before: [ActionBefore], _ repository: any LifeOSRepository) async {
        guard let life else { return }
        let days = before.filter { $0.star != nil }.compactMap { before in
            if case .on(let day) = before.was { day } else { life.actions.first { $0.id == before.id }?.doDate }
        }
        for day in Set(days) { if let now = try? await repository.day(day, in: life).entry { didStore(now) } }
    }

    /// Why a row in the list of today cannot be starred.
    func ofAnotherDay(_ action: Action) -> String {
        "Only Actions of today can be starred. This is one of \(action.doDate.short(today: today))."
    }

    /// Stars or unstars. For one of an earlier day, it brings the Action to today with a star.
    func toggleStar(_ action: Action) async {
        await inTurn { [self] in await toggleStarNow(action) }.value
    }
    private func toggleStarNow(_ action: Action) async {
        failure = nil
        guard let before = snapshot?.entry else { return }
        var entry = before
        let comesToday = action.isOpen && action.doDate < today
        do throws(DailyEntry.Refused) {
            try entry.toggleStar(comesToday ? action.moved(to: today, today: today) : action)
        } catch {
            return refuse(
                error == .threeAlready ? "Three is the most for one day." : ofAnotherDay(action),
                about: action.id.uuid)
        }
        forgetTyping()
        var step: Step?
        await save(action.id.uuid) { (repository, today) async throws(ServerRefusal) in
            var back: [ActionChange] = []
            if comesToday {
                let move = ActionChange.move(to: today)
                try await repository.apply(move, to: action, today: today)
                back = move.undone(for: action)
                step = .action(.init(action: action, back: back), entry: before)
            }
            didStore(try await repository.save(entry))
            step = .action(.init(action: action, back: back), entry: before)
        }
        if let step { remember(step) }
    }

    /// Does `work` once every save before it has ended, and every change that has a subject. A change
    /// to an Action can take its star from a day.
    private func inTurn(_ work: @escaping () async -> Void) -> Task<Void, Never> {
        let last = recordSave
        turns += 1
        let next = Task {
            await last?.value
            while let subject = saving.first { await end(of: subject) }
            await work()
            turns -= 1
        }
        recordSave = next
        return next
    }

    // Until the screen has loaded again, it shows what the server says it stored,
    // so that what comes next goes over that.

    private func didStore(_ entry: DailyEntry) {
        daySnapshot?.didStore(entry)
        reflections.refresh(entry)
    }
    private func didStore(_ review: WeeklyReview) {
        weekSnapshot?.didStore(review)
        reviewSnapshot?.didStore(review)
        weeklyNotes.refresh(review)
    }
    private func didStore(_ review: DuoCycleReview) {
        life?.didStore(review)
        cycleNotes.refresh(review)
    }
    private func didStore(_ review: AnnualReview) {
        yearSnapshot?.didStore(review)
        annualTexts.refresh(review)
    }

    // MARK: Undo

    /// Whether ⌘Z has something to take back, or will once it is saved.
    var canUndo: Bool {
        switch place {
        case .day, .overview, .aspiration, .week, .duoCycle, .year: break
        default: return false
        }
        guard dialog == nil, palette == nil, !isUnreachable else { return false }
        return steps.last.map(isInSight) == true || !saving.isEmpty || turns > 0
    }
    private func isInSight(_ step: Step) -> Bool {
        // The End of day panel is over the Actions. It has the Trackers, and what it moved itself.
        let isInPanel =
            switch step {
            case .value, .together(_, inEndOfDay: true): true
            default: false
            }
        return isOnScreen(step) && (isInPanel || !isEndOfDayOpen)
    }
    /// Whether the open screen shows what `step` brings back.
    private func isOnScreen(_ step: Step) -> Bool {
        switch (place, step) {
        case (.duoCycle, .removal), (.year, .removal): true
        case (_, .removal): false
        // What was dropped has left Day too.
        case (.day, _), (.aspiration, .drop), (.overview, .drop): true
        case (.aspiration, .activity), (.overview, .activity), (.week, .activity), (.duoCycle, .activity): true
        default: false
        }
    }

    /// Takes back the last change, and selects what it was about.
    func undo() async {
        guard canUndo else { return }
        await inTurn { [self] in await undoNow() }.value
    }
    private func undoNow() async {
        guard let step = steps.last, isInSight(step) else { return }
        steps.removeLast()
        let refusal =
            switch step {
            case .action(let part, let entry): await takeBack(part, entry)
            case .together(let before, _): await takeBack(before)
            case .value(let earlier, let tracker, let day): await takeBack(tracker, on: day, to: earlier)
            case .drop(let dropped, let node): await takeBack(dropped, node)
            case .removal(let cycle): await takeBack(cycle)
            case .activity(let aspiration): await takeBack(aspiration)
            }
        if refusal?.reason == .unreachable { steps.append(step) }
    }
    private func takeBack(_ part: Step.Part, _ earlier: DailyEntry?) async -> ServerRefusal? {
        let id = part.action.id
        // The open menu may be about another Action.
        if selection != id { closePanels() }
        notice = nil
        let refusal = await save(id.uuid) { (repository, today) async throws(ServerRefusal) in
            guard let life else { return }
            let action = life.actions.first { $0.id == id } ?? part.action
            for back in part.back { try await repository.apply(back, to: action, today: today) }
            guard let earlier else { return }
            let stored = try await repository.day(earlier.date, in: life).entry
            var entry = stored
            entry.restoreStar(of: id, from: earlier)
            if entry != stored { didStore(try await repository.save(entry)) }
        }
        stepNumber += 1
        let isShown = plan?.actions.contains { $0.id == id } == true
        if let refusal {
            if !isShown, refusal.reason != .changedElsewhere { refuse(refusal.message) }
        } else if isShown {
            selection = id
        } else if case .move(let day) = part.back.last {
            say("Moved back to \(name(of: day))", canUndo: false)
        } else {
            say("Undone", canUndo: false)
        }
        return refusal
    }
    /// Selects the ones that are in the list again, unless the End of day panel is over it.
    private func takeBack(_ before: [ActionBefore]) async -> ServerRefusal? {
        closePanels()
        notice = nil
        let refusal = await save(UUID()) { (repository, today) async throws(ServerRefusal) in
            try await repository.takeBack(before, today: today)
            await followStars(of: before, repository)
        }
        stepNumber += 1
        if let refusal {
            refuse(refusal.message)
        } else if !isEndOfDayOpen, let shown = ActionSelection(plan?.actions.map(\.id).filter { id in before.contains { $0.id == id } } ?? []) {
            selected = shown
        } else {
            say("Undone", canUndo: false)
        }
        return refusal
    }
    private func takeBack(_ tracker: Tracker, on day: Day, to earlier: TrackedValue?) async -> ServerRefusal? {
        closePanels()
        notice = nil
        let refusal = await save(nil) { (repository, today) async throws(ServerRefusal) in
            try await repository.record(earlier, for: tracker.id, on: day, today: today)
        }
        stepNumber += 1
        if refusal == nil {
            let value = text(of: earlier, tracker).map { "is \($0) again" } ?? "has no value again"
            say("\(tracker.name)\(day == self.day ? "" : " on \(name(of: day))") \(value)", canUndo: false)
        }
        return refusal
    }

    private func takeBack(_ dropped: Dropped, _ node: Node) async -> ServerRefusal? {
        closePanels()
        (notice, self.node) = (nil, node)
        let refusal = await save(node.uuid) { (repository, _) async throws(ServerRefusal) in
            try await repository.takeBack(dropped)
        }
        stepNumber += 1
        if let refusal {
            // Day has no row that could say it.
            if case .day = place, refusal.reason != .changedElsewhere { refuse(refusal.message) }
        } else {
            say("Undone", canUndo: false)
        }
        return refusal
    }

    private func takeBack(_ cycle: DuoCycle) async -> ServerRefusal? {
        closePanels()
        notice = nil
        let refusal = await save(cycle.id.uuid) { (repository, _) async throws(ServerRefusal) in try await repository.create(cycle) }
        stepNumber += 1
        // Neither screen has a place for an error. Another client may have planned over these weeks.
        say(refusal?.message ?? "Undone", canUndo: false)
        return refusal
    }

    private func takeBack(_ aspiration: LifeAspiration) async -> ServerRefusal? {
        closePanels()
        notice = nil
        let refusal = await save(aspiration.id.uuid) { (repository, _) async throws(ServerRefusal) in
            try await repository.set(isActive: aspiration.isActive, of: aspiration.id)
        }
        stepNumber += 1
        if let refusal {
            switch place {
            case .aspiration, .overview: break
            case .day: refuse(refusal.message)
            // Neither Week nor DuoCycle has a row that could say it.
            default: say(refusal.message, canUndo: false)
            }
        } else {
            say("Undone", canUndo: false)
        }
        return refusal
    }

    private func remember(_ step: Step) {
        // The screen can close while the change saves.
        guard isOnScreen(step) else { return }
        steps.append(step)
        stepNumber += 1
    }
    private func forgetSteps() { (steps, notice) = ([], nil) }

    /// Shows `text` for five seconds. ⌘Z goes on working after that.
    private func say(_ text: String, canUndo: Bool, toLog: Interaction? = nil) {
        notice = Notice(text: text, canUndo: canUndo, toLog: toLog)
        noticeTime?.cancel()
        noticeTime = Task {
            try? await Task.sleep(for: .seconds(5))
            if !Task.isCancelled { notice = nil }
        }
    }
    private func name(of day: Day) -> String {
        switch today.days(until: day) {
        case 0: "today"
        case 1: "tomorrow"
        default: "\(day.weekdayShort) \(day.short(today: today))"
        }
    }

    func record(_ value: TrackedValue?, for tracker: Tracker) async {
        let day = day
        if value == nil, case .number = tracker.kind {
            typedNumbers[NumberKey(day: day, tracker: tracker.id)] = TypedNumber(text: "", error: nil)
        }
        await inTurn { [self] in await record(value, for: tracker, on: day) }.value
    }

    /// Only in turn, so that each value finds the one before it.
    private func record(_ value: TrackedValue?, for tracker: Tracker, on day: Day) async {
        forgetTyping()
        let key = NumberKey(day: day, tracker: tracker.id), typed = typedNumbers[key]?.text
        var step: Step?
        let refusal = await save(nil) { (repository, today) async throws(ServerRefusal) in
            guard let life else { return }
            let earlier = try await repository.day(day, in: life).values[tracker.id]
            try await repository.record(value, for: tracker.id, on: day, today: today)
            if earlier != value { step = .value(earlier, tracker, day) }
        }
        if refusal == nil, let step { remember(step) }
        if refusal?.reason == .unreachable { textWaitsForServer = true }
        // What was typed during the save is not saved yet.
        if refusal == nil, typedNumbers[key]?.text == typed { typedNumbers[key] = nil }
    }

    // MARK: Typed text

    /// The open day's reflection, as typed.
    var reflection: String {
        get { snapshot.map { reflections.current($0.entry).reflection } ?? "" }
        set {
            // A field also sets its text when the keyboard leaves it.
            guard let stored = snapshot?.entry, newValue != reflection else { return }
            var entry = reflections.current(stored)
            entry.reflect(newValue)
            reflections.type(entry, over: stored)
            textChanged(.record(.day(stored.date)))
        }
    }
    var reflectionQuestion: String { day == today ? "How did today go?" : "How did the day go?" }
    /// The notes of the week under review, as typed.
    var notes: String {
        get { reviewed.map { weeklyNotes.current($0.review).notes } ?? "" }
        set {
            guard let stored = reviewed?.review else { return }
            var review = weeklyNotes.current(stored)
            review.write(newValue)
            weeklyNotes.type(review, over: stored)
            textChanged(.record(.week(stored.week)))
        }
    }
    /// The open year's review, as typed.
    var annual: AnnualReview {
        get { year.map { annualTexts.current($0.review) } ?? AnnualReview(year: 0) }
        set {
            guard let stored = year?.review else { return }
            annualTexts.type(newValue, over: stored)
            textChanged(.record(.annualReview(stored.year)))
        }
    }
    /// The review of a DuoCycle that is over, as typed.
    func review(of cycle: RecordID<DuoCycle>) -> DuoCycleReview {
        cycleNotes.current(life?.review(of: cycle) ?? DuoCycleReview(cycle: cycle))
    }
    func write(_ notes: String, about cycle: RecordID<DuoCycle>) {
        guard let stored = life?.review(of: cycle) else { return }
        var review = cycleNotes.current(stored)
        review.write(notes)
        cycleNotes.type(review, over: stored)
        textChanged(.record(.duoCycle(cycle)))
    }

    /// What the open screen writes in.
    private var openText: Writing? {
        switch place {
        case .day(let day): .day(day)
        case .week(let monday): .week(WeeklyReview.week(with: monday, today: today))
        case .annualReview(let year): .annualReview(year)
        default: nil
        }
    }

    /// What to say about the open screen's reflection, notes, or review.
    var textStatus: String? { openText.flatMap(status) }
    /// `nil` while there is nothing to worry about: every way out of a text saves it.
    func status(of text: Writing) -> String? {
        let (isUnsaved, isHeldUp) =
            switch text {
            case .day(let day): (reflections.unsaved(day) != nil, reflections.isHeldUp(day))
            case .week(let monday): (weeklyNotes.unsaved(monday) != nil, weeklyNotes.isHeldUp(monday))
            case .duoCycle(let cycle): (cycleNotes.unsaved(cycle) != nil, cycleNotes.isHeldUp(cycle))
            case .annualReview(let year): (annualTexts.unsaved(year) != nil, annualTexts.isHeldUp(year))
            }
        if isUnsaved { return isHeldUp || isUnreachable ? "Not saved yet" : nil }
        return savedText == text ? "Saved" : nil
    }
    private func couldNotSave(_ text: Writing) {
        switch text {
        case .day(let day): reflections.couldNotSave(day)
        case .week(let monday): weeklyNotes.couldNotSave(monday)
        case .duoCycle(let cycle): cycleNotes.couldNotSave(cycle)
        case .annualReview(let year): annualTexts.couldNotSave(year)
        }
    }

    private var unsavedTexts: [Writing] {
        reflections.unsavedKeys.map(Writing.day) + weeklyNotes.unsavedKeys.map(Writing.week)
            + cycleNotes.unsavedKeys.map(Writing.duoCycle) + annualTexts.unsavedKeys.map(Writing.annualReview)
            + Set(typedNumbers.keys.map(\.day)).map(Writing.day)
    }

    /// Saves what is typed in `texts`, in order. It works from the drafts, so the screen may close meanwhile.
    @discardableResult
    func saveText(on texts: [Writing]) -> Task<Void, Never> {
        inTurn { [self] in for text in texts { await saveTextNow(on: text) } }
    }
    /// With nothing typed there is no save, because ⌘Z would wait for it.
    func saveOpenText() { if let openText, unsavedTexts.contains(openText) { saveText(on: [openText]) } }
    /// ⌘S, for someone who wants to be sure. It saves only what saves by itself too, and closes nothing.
    /// `false` when there is no such text here.
    func saveTyped() -> Bool {
        guard openText != nil || !unsavedTexts.isEmpty || !actionDrafts.isEmpty else { return false }
        saveText(on: unsavedTexts)
        Task { await saveActionDrafts() }
        return true
    }

    private func saveTextNow(on text: Writing) async {
        switch text {
        case .day(let day):
            for key in typedNumbers.keys where key.day == day {
                if let tracker = life?.trackers.first(where: { $0.id == key.tracker }) { await saveNumber(tracker, on: day) }
            }
            if let entry = reflections.unsaved(day) {
                await saveText(on: text) { (repository, _) async throws(ServerRefusal) in
                    let stored = try await repository.save(entry)
                    reflections.didSave(entry, as: stored)
                    didStore(stored)
                }
            }
        case .week(let monday):
            if let review = weeklyNotes.unsaved(monday) {
                await saveText(on: text) { (repository, _) async throws(ServerRefusal) in
                    try await store(review, with: repository)
                }
            }
        case .annualReview(let year):
            if let review = annualTexts.unsaved(year) {
                await saveText(on: text) { (repository, _) async throws(ServerRefusal) in
                    try await store(review, with: repository)
                }
            }
        case .duoCycle(let cycle):
            if let review = cycleNotes.unsaved(cycle) {
                await saveText(on: text) { (repository, today) async throws(ServerRefusal) in
                    try await store(review, with: repository, today)
                }
            }
        }
    }

    private func saveText(on text: Writing, _ work: Work) async {
        let refusal = await save(nil, work)
        if refusal?.reason == .unreachable { textWaitsForServer = true }
        guard refusal == nil else {
            couldNotSave(text)
            failure?.text = .record(text)
            return
        }
        savedText = text
        savedSign?.cancel()
        savedSign = Task {
            try? await Task.sleep(for: .seconds(3))
            if !Task.isCancelled { savedText = nil }
        }
    }

    func numberText(for tracker: Tracker) -> String {
        if let typed = typedNumbers[NumberKey(day: day, tracker: tracker.id)] { return typed.text }
        return if case .number(let text) = snapshot?.values[tracker.id] { text } else { "" }
    }
    func numberError(for tracker: Tracker) -> String? { typedNumbers[NumberKey(day: day, tracker: tracker.id)]?.error }

    /// What the stored number usually is, when it looks like a slip.
    func usualNumber(for tracker: Tracker) -> String? {
        guard let snapshot, typedNumbers[NumberKey(day: day, tracker: tracker.id)] == nil else { return nil }
        return tracker.usual(ratherThan: snapshot.values[tracker.id], after: snapshot.earlier[tracker.id] ?? [])
    }

    /// An error follows the text, but a new one waits for the save, so that half a number is not an error.
    func typeNumber(_ text: String, for tracker: Tracker) {
        guard text != numberText(for: tracker) else { return }
        let hadError = numberError(for: tracker) != nil
        typedNumbers[NumberKey(day: day, tracker: tracker.id)] = TypedNumber(
            text: text, error: hadError ? tracker.problem(withNumber: text) : nil)
    }

    private func saveNumber(_ tracker: Tracker, on day: Day) async {
        let key = NumberKey(day: day, tracker: tracker.id)
        guard let typed = typedNumbers[key], case .number(_, let decimals) = tracker.kind else { return }
        do throws(Tracker.Invalid) {
            let value = try Tracker.number(from: typed.text, decimals: decimals)
            typedNumbers[key]?.error = nil
            if let shown = snapshot, shown.day == day, shown.values[tracker.id] == value {
                typedNumbers[key] = nil
            } else {
                await record(value, for: tracker, on: day)
            }
        } catch { typedNumbers[key]?.error = error.reason }
    }

    /// What `field` in the menu of `action` shows.
    func typedText(in field: ActionDraft.Field, of action: Action) -> String {
        actionDrafts[action.id]?[field] ?? field.text(of: action)
    }
    func type(_ text: String, in field: ActionDraft.Field, of action: Action) {
        // A field also sets its text when the keyboard leaves it.
        guard text != typedText(in: field, of: action) else { return }
        actionDrafts[action.id, default: ActionDraft()][field] = text
        textChanged(.action(action.id))
    }

    /// Saves what is typed in the menu of an Action. What cannot be saved stays there.
    @discardableResult
    func saveTyped(in id: RecordID<Action>) async -> ServerRefusal? {
        // Closing the menu and what closed it both ask for this. The second finds nothing left to change.
        while saving.contains(id.uuid) { await end(of: id.uuid) }
        guard let draft = actionDrafts[id], let action = life?.actions.first(where: { $0.id == id }) else { return nil }
        for change in draft.changes(to: action, today: today) {
            guard let refusal = await applyNow(change, to: id) else { continue }
            if refusal.reason == .unreachable { textWaitsForServer = true }
            failure?.text = .action(id)
            return refusal
        }
        // It may have been typed in meanwhile.
        if let stored = life?.actions.first(where: { $0.id == id }) { actionDrafts[id] = actionDrafts[id]?.unsaved(in: stored, today: today) }
        return nil
    }
    private func saveActionDrafts() async { for id in actionDrafts.keys { await saveTyped(in: id) } }

    func keep(_ text: KeptText?, as key: String) {
        kept[key] = text
        textChanged(.kept(key))
    }
    /// Forgets the text once it is saved. A refusal stays with it.
    func finish(_ key: String, _ refusal: ServerRefusal?) {
        if refusal == nil { keep(nil, as: key) } else { failure?.text = .kept(key) }
    }

    /// Whether closing the app now would lose something.
    public var hasUnsavedText: Bool { !unsavedTexts.isEmpty || !actionDrafts.isEmpty || !unsavable.isEmpty }

    /// Saves what it can. Returns the names of what is still only typed.
    public func saveAllText() async -> [String] {
        await saveText(on: unsavedTexts).value
        await saveActionDrafts()
        let numbers = typedNumbers.map { key, typed in
            "\(life?.trackers.first { $0.id == key.tracker }?.name ?? "Tracker"): \(typed.text)"
        }
        return reflections.unsavedKeys.map { "Reflection, \($0.long(today: today))" } + numbers
            + weeklyNotes.unsavedKeys.map { "Weekly notes, \(Day.week($0, today: today))" }
            + (life?.duoCycles ?? []).filter { cycleNotes.unsaved($0.id) != nil }.map { "DuoCycle review, \($0.range(today: today))" }
            + annualTexts.unsavedKeys.map { "Annual review, \($0)" } + unsavedInMenus + unsavable
    }
    private var unsavedInMenus: [String] {
        actionDrafts.flatMap { id, draft in
            let title = life?.actions.first { $0.id == id }?.title.text ?? "an Action"
            return draft.fields.map { "\($0.rawValue) of \(title)" }
        }.sorted()
    }
    /// What only a person can finish.
    private var unsavable: [String] {
        (dialog != nil && (isFormTyped || isNamingTopic) ? ["The open form"] : [])
            + (draftTitle.allSatisfy(\.isWhitespace) ? [] : ["New Action: \(draftTitle)"])
            + kept.values.filter(\.isTyped).map(\.name).sorted()
    }

    // MARK: Reviews

    /// Changes the review that the footer shows, with the typed notes.
    func changeReview(_ edit: @escaping (inout WeeklyReview) -> Void) async {
        await inTurn { [self] in
            guard let stored = reviewed?.review else { return }
            var review = weeklyNotes.unsaved(stored.week) ?? stored
            edit(&review)
            isCompleting = review.isComplete
            let refusal = await change { [review] (repository, _) async throws(ServerRefusal) in try await store(review, with: repository) }
            if refusal != nil { couldNotSave(.week(stored.week)) }
            isCompleting = false
        }.value
    }
    private func store(_ review: WeeklyReview, with repository: any LifeOSRepository) async throws(ServerRefusal) {
        let stored = try await repository.save(review)
        weeklyNotes.didSave(review, as: stored)
        didStore(stored)
    }

    /// Changes the review of a DuoCycle that is over, with the typed notes.
    func changeReview(of cycle: RecordID<DuoCycle>, _ edit: @escaping (inout DuoCycleReview) -> Void) async {
        await inTurn { [self] in
            guard let stored = life?.review(of: cycle) else { return }
            var review = cycleNotes.unsaved(cycle) ?? stored
            edit(&review)
            isCompleting = review.isComplete
            let refusal = await change { [review] (repository, today) async throws(ServerRefusal) in
                try await store(review, with: repository, today)
            }
            if refusal != nil { couldNotSave(.duoCycle(cycle)) }
            isCompleting = false
        }.value
    }
    private func store(_ review: DuoCycleReview, with repository: any LifeOSRepository, _ today: Day) async throws(ServerRefusal) {
        let stored = try await repository.save(review, today: today)
        cycleNotes.didSave(review, as: stored)
        didStore(stored)
    }

    /// Changes the open year's review, with the typed text.
    func changeAnnual(_ edit: @escaping (inout AnnualReview) -> Void) async {
        await inTurn { [self] in
            guard let stored = year?.review else { return }
            var review = annualTexts.unsaved(stored.year) ?? stored
            edit(&review)
            isCompleting = review.isComplete
            let refusal = await change { [review] (repository, _) async throws(ServerRefusal) in try await store(review, with: repository) }
            if refusal != nil { couldNotSave(.annualReview(stored.year)) }
            isCompleting = false
        }.value
    }
    private func store(_ review: AnnualReview, with repository: any LifeOSRepository) async throws(ServerRefusal) {
        let stored = try await repository.save(review)
        annualTexts.didSave(review, as: stored)
        didStore(stored)
    }

    // MARK: Dropping

    /// Drops a Goal with what is unfinished under it, so that ⌘Z can bring all of it back.
    func drop(_ goal: Goal) async {
        await drop(.goal(goal.id)) { (repository, today) async throws(ServerRefusal) in
            try await repository.drop(goal.id, on: today)
        }
    }
    /// Does what a button of `goal` says.
    func change(_ goal: Goal, by change: LifeOSDomain.Change<Goal.Status>) async {
        if change.status == .dropped { return await drop(goal) }
        await self.change(goal.id.uuid) { (repository, _) async throws(ServerRefusal) in
            try await repository.set(change.status, of: goal.id)
        }
    }
    /// Drops a Project with its open Actions, so that ⌘Z can bring all of them back.
    func drop(_ project: Project) async {
        await drop(.project(project.id)) { (repository, today) async throws(ServerRefusal) in
            try await repository.drop(project.id, on: today)
        }
    }
    /// Drops a Routine with its open Actions, so that ⌘Z can bring all of them back.
    func drop(_ routine: Routine) async {
        await drop(.routine(routine.id)) { (repository, today) async throws(ServerRefusal) in
            try await repository.drop(routine.id, on: today)
        }
    }
    /// Does what a button of `routine` says.
    func change(_ routine: Routine, by change: LifeOSDomain.Change<Routine.Status>) async {
        if change.status == .dropped { return await drop(routine) }
        await self.change(routine.id.uuid) { (repository, _) async throws(ServerRefusal) in
            try await repository.set(change.status, of: routine.id)
        }
    }
    /// In turn, because it can take stars, which changes days that may be being saved.
    private func drop(_ node: Node, _ work: @escaping (LifeOSRepository, Day) async throws(ServerRefusal) -> Dropped) async {
        await inTurn { [self] in
            forgetTyping()
            var dropped = Dropped()
            let refusal = await save(node.uuid) { (repository, today) async throws(ServerRefusal) in
                dropped = try await work(repository, today)
            }
            guard refusal == nil, !dropped.isEmpty else { return }
            remember(.drop(dropped, node))
            say(life?.summary(of: dropped) ?? "Dropped", canUndo: true)
        }.value
    }

    /// Makes an active Life Aspiration inactive, and an inactive one active.
    func changeActivity(of aspiration: LifeAspiration) async {
        await inTurn { [self] in
            let refusal = await save(aspiration.id.uuid) { (repository, _) async throws(ServerRefusal) in
                try await repository.set(isActive: aspiration.change.status, of: aspiration.id)
            }
            guard refusal == nil, let life else { return }
            remember(.activity(aspiration))
            say(life.summary(ofChanging: aspiration), canUndo: true)
        }.value
    }

    /// Removes a DuoCycle that has not begun, with its priorities, so that ⌘Z can bring it back.
    func remove(_ cycle: DuoCycle) async -> ServerRefusal? {
        var refusal: ServerRefusal?
        await inTurn { [self] in
            forgetTyping()
            refusal = await save(cycle.id.uuid) { (repository, today) async throws(ServerRefusal) in
                try await repository.remove(cycle, today: today)
            }
            guard refusal == nil else { return }
            remember(.removal(cycle))
            say("Removed the DuoCycle from \(cycle.start.short(today: today))", canUndo: true)
        }.value
        return refusal
    }

    // MARK: DuoCycles, Trackers, and NeuroBits

    // The server refuses a save over a newer version. So each change waits for the ones
    // before it, and starts from what they left, not from what was on screen at the click.

    func toggleAchieved(_ index: Int, in id: RecordID<DuoCycle>) async {
        await inTurn { [self] in
            guard var cycle = life?.duoCycles.first(where: { $0.id == id }) else { return }
            cycle.toggleAchieved(index)
            await change { [cycle] (repository, today) async throws(ServerRefusal) in
                try await repository.save(cycle, today: today)
            }
        }.value
    }

    /// `edit` gets the Tracker, and how many are active. A change to one can shift
    /// others, so it waits for changes to every Tracker.
    @discardableResult
    func changeTracker(_ id: RecordID<Tracker>, _ edit: @escaping (Tracker, _ active: Int) -> Tracker) async -> ServerRefusal? {
        var refusal: ServerRefusal?
        await inTurn { [self] in
            guard let life, let tracker = life.trackers.first(where: { $0.id == id }) else { return }
            let changed = edit(tracker, life.activeTrackers.count)
            refusal = await change(id.uuid) { (repository, _) async throws(ServerRefusal) in try await repository.save(changed) }
        }.value
        return refusal
    }
    /// Up or down the list, and no further than its end.
    func moveTracker(_ id: RecordID<Tracker>, by step: Int) async {
        await changeTracker(id) { tracker, active in tracker.with(position: min(max(tracker.position + step, 0), active - 1)) }
    }

    func changeNeuroBit(_ id: RecordID<NeuroBit>, _ edit: @escaping (inout NeuroBit) -> Void) async {
        await inTurn { [self] in
            guard var bit = knowledge?.neuroBits.first(where: { $0.id == id }) else { return }
            edit(&bit)
            await change(id.uuid) { [self, bit] (repository, _) async throws(ServerRefusal) in
                // Another screen may be open by now, and that one does not load NeuroBits.
                let stored = try await repository.save(bit)
                knowledge?.didStore(stored)
            }
        }.value
    }

    // MARK: Notables

    func unmark(_ notable: Notable) async {
        let refusal = await change(notable.id.uuid) { (repository, _) async throws(ServerRefusal) in
            try await repository.unmark(notable.id)
        }
        guard refusal == nil else { return }
        unmarked = notable
        try? await Task.sleep(for: .seconds(5))
        if unmarked?.id == notable.id { unmarked = nil }
    }
    func undoUnmark() async {
        guard let notable = unmarked else { return }
        unmarked = nil
        await change { (repository, _) async throws(ServerRefusal) in try await repository.mark(notable) }
    }
}
