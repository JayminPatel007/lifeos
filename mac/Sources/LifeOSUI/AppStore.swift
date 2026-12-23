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
    enum Place: Equatable {
        case day(Day), week(Day), duoCycle, year(Int), annualReview(Int), trackers
        case overview, aspiration(RecordID<LifeAspiration>)
        case topics, topic(RecordID<Topic>), neuroBits, people, remembrance(Int)

        var zone: Zone {
            switch self {
            case .day: .focus
            case .week, .duoCycle, .year, .annualReview, .trackers: .cycles
            case .overview, .aspiration: .alignment
            case .topics, .topic, .neuroBits, .people, .remembrance: .knowledge
            }
        }
    }
    /// A Goal, Project, or Routine in the tree of a Life Aspiration.
    enum Node: Equatable {
        case goal(RecordID<Goal>), project(RecordID<Project>), routine(RecordID<Routine>)
    }
    struct Failure { let subject: UUID?, message: String }
    typealias Work = (any LifeOSRepository, Day) async throws(ServerRefusal) -> Void

    private let repository: any LifeOSRepository
    private let clock: () -> Day
    private let saveTheme: (Theme) -> Void
    private var generation = 0
    private var failedPings = 0
    private var lastPlace: [Zone: Place] = [:]

    private(set) var today: Day
    private(set) var place: Place

    private(set) var life: LifeData?
    private(set) var pillars: PillarsAndPurpose?
    private(set) var completedReviews: Set<Day> = []
    private(set) var knowledge: KnowledgeData?
    private var daySnapshot: DaySnapshot?
    private var weekSnapshot: WeekSnapshot?
    private var yearSnapshot: YearSnapshot?

    private(set) var isUnreachable = false
    /// Why the open screen could not be loaded.
    private(set) var loadFailure: String?
    /// What went wrong with the last change, and which record it was about.
    private(set) var failure: Failure?
    /// Someone else changed what was being saved.
    private(set) var conflict: String?
    private(set) var saving: Set<UUID> = []
    private(set) var trackerErrors: [RecordID<Tracker>: String] = [:]

    private(set) var theme: Theme
    var selection: RecordID<Action>?
    var node: Node?
    var selectedBit: RecordID<NeuroBit>?
    var selectedPerson: RecordID<Person>?
    var bitFilter: NeuroBit.Kind?
    var dialog: Dialog? {
        didSet {
            if dialog != nil { dialogNumber += 1 }
            (isFormTyped, isAskingToDiscard) = (dialog?.startsTyped ?? false, false)
        }
    }
    /// Tells a form from the one before it, which may still be fading out with its text.
    private(set) var dialogNumber = 0
    /// The open form has something in it that is not saved.
    private var isFormTyped = false
    /// The open form asks whether to throw that away.
    private(set) var isAskingToDiscard = false
    private(set) var panels: [Panel] = []
    var isEndOfDayOpen = false
    private(set) var isReviewOpen = false
    /// Goes up when the New Action field should take the keyboard.
    private(set) var newActionFocus = 0

    var draftTitle = ""
    var draftPriority = Priority.p2
    var draftProject: RecordID<Project>?
    var draftReflection = ""
    /// Only what is typed and not saved. `numberText` adds the stored values.
    private var draftNumbers: [RecordID<Tracker>: String] = [:]
    var draftNotes = ""
    var draftAnnual = AnnualReview(year: 0)
    private(set) var unmarked: Notable?

    public init(
        repository: any LifeOSRepository, theme: Theme = .dark, saveTheme: @escaping (Theme) -> Void = { _ in },
        clock: @escaping () -> Day
    ) {
        (self.repository, self.clock, self.theme, self.saveTheme) = (repository, clock, theme, saveTheme)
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
    var year: YearSnapshot? {
        switch place {
        case .year(let year), .annualReview(let year): yearSnapshot?.review.year == year ? yearSnapshot : nil
        default: nil
        }
    }

    func go(_ place: Place) {
        closeEverything()
        guard place != self.place else { return }
        saveText()
        lastPlace[self.place.zone] = self.place
        self.place = place
        (selection, node, failure, conflict, loadFailure, unmarked) = (nil, nil, nil, nil, nil, nil)
        (trackerErrors, draftNumbers) = ([:], [:])
        Task { await load() }
    }
    func open(_ day: Day) { go(.day(day)) }
    func open(_ goal: Goal) {
        go(.aspiration(goal.aspiration))
        node = .goal(goal.id)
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

    /// Opens Day with the New Action field ready for `project`.
    func planAction(for project: Project? = nil) {
        go(.day(today))
        draftProject = project?.id
        newActionFocus += 1
    }

    func show(_ content: Panel.Content, under frame: CGRect) { panels.append(Panel(content: content, anchor: frame)) }
    func closePanel() { _ = panels.popLast() }
    func closePanels() { panels = [] }
    func openReview() { isReviewOpen = true }
    func closeReview() {
        isReviewOpen = false
        saveText()
    }
    private func closeEverything() {
        if isReviewOpen { closeReview() }
        (panels, dialog, isEndOfDayOpen) = ([], nil, false)
    }
    /// Escape: closes the topmost thing. `false` when nothing was open.
    func closeTopmost() -> Bool {
        if !panels.isEmpty { closePanel() } else if dialog != nil { leaveForm() } else if isEndOfDayOpen {
            isEndOfDayOpen = false
        } else if isReviewOpen { closeReview() } else if selection != nil { selection = nil } else { return false }
        return true
    }

    /// Closes the form, or asks first when that would lose something. Asking a second time goes on with the form.
    private func leaveForm() {
        if isFormTyped { isAskingToDiscard.toggle() } else { dialog = nil }
    }
    func keepEditing() { isAskingToDiscard = false }
    /// `false` when a form has to be answered first.
    func mayLeaveForm() -> Bool {
        guard dialog != nil, isFormTyped else { return true }
        isAskingToDiscard = true
        return false
    }
    func formChanged(_ number: Int, isTyped: Bool) {
        // A closed form can still report while it fades out.
        guard dialog != nil, number == dialogNumber else { return }
        (isFormTyped, isAskingToDiscard) = (isTyped || dialog?.startsTyped == true, false)
    }

    // MARK: Loading

    public func load() async {
        generation += 1
        let mine = generation, place = place
        let week: Day =
            switch place {
            case .day(let day): day.monday
            case .week(let monday): monday
            default: today.monday
            }
        do throws(ServerRefusal) {
            try await repository.planRoutines(today: today)
            let life = try await repository.life(today: today, week: week)
            var day: DaySnapshot?, weekly: WeekSnapshot?, yearly: YearSnapshot?
            var known: KnowledgeData?, purpose: PillarsAndPurpose?, reviews: Set<Day>?
            switch place {
            case .day(let date): day = try await repository.day(date, in: life)
            case .week(let monday): weekly = try await repository.week(monday, in: life)
            case .year(let year), .annualReview(let year): yearly = try await repository.year(year, in: life)
            case .duoCycle: if let cycle = life.duoCycle { reviews = try await repository.completedReviews(in: cycle) }
            case .overview: purpose = try await repository.pillars()
            case .topics, .topic, .neuroBits, .people, .remembrance: known = try await repository.knowledge()
            case .trackers, .aspiration: break
            }
            // A newer load, or another screen, has taken over.
            guard mine == generation else { return }
            self.life = life
            if let day { show(day) }
            if let weekly { show(weekly) }
            if let yearly { show(yearly) }
            if let known { knowledge = known }
            if let purpose { pillars = purpose }
            if let reviews { completedReviews = reviews }
            (isUnreachable, loadFailure, failedPings) = (false, nil, 0)
        } catch {
            guard mine == generation else { return }
            loadFailure = error.message
        }
    }

    // Each keeps text that is typed but not saved.

    private func show(_ fresh: DaySnapshot) {
        if daySnapshot?.day != fresh.day || draftReflection == daySnapshot?.entry.reflection {
            draftReflection = fresh.entry.reflection
        }
        if daySnapshot?.day != fresh.day { (trackerErrors, draftNumbers) = ([:], [:]) }
        daySnapshot = fresh
    }
    private func show(_ fresh: WeekSnapshot) {
        if weekSnapshot?.monday != fresh.monday || draftNotes == weekSnapshot?.review.notes {
            draftNotes = fresh.review.notes
        }
        weekSnapshot = fresh
    }
    private func show(_ fresh: YearSnapshot) {
        if let old = yearSnapshot?.review, old.year == fresh.review.year, isAnnualDirty(against: old) {
            draftAnnual = AnnualReview(
                year: old.year, highlights: draftAnnual.highlights, lessons: draftAnnual.lessons,
                nextFocus: draftAnnual.nextFocus, isComplete: fresh.review.isComplete, version: fresh.review.version)
        } else {
            draftAnnual = fresh.review
        }
        yearSnapshot = fresh
    }
    private func isAnnualDirty(against old: AnnualReview) -> Bool {
        (draftAnnual.highlights, draftAnnual.lessons, draftAnnual.nextFocus) != (old.highlights, old.lessons, old.nextFocus)
    }

    /// Asks the server whether it is there, and follows the date. The app
    /// calls this once a second.
    public func tick() async {
        let now = clock()
        if now != today {
            let wasToday = place == .day(today)
            today = now
            if wasToday { place = .day(now) }
            await load()
            return
        }
        do {
            try await repository.ping()
            let wasGone = isUnreachable || (life == nil && failedPings > 0)
            (isUnreachable, failedPings) = (false, 0)
            if wasGone { await load() }
        } catch {
            // One lost ping is a blip, not an outage.
            failedPings += 1
            if failedPings >= 3 { isUnreachable = true }
        }
    }

    /// Takes the server's version of what someone else changed.
    func reload() async {
        (conflict, daySnapshot, weekSnapshot, yearSnapshot) = (nil, nil, nil, nil)
        await load()
    }

    // MARK: Changing

    /// Saves, then loads the screen again. Returns what the server refused.
    @discardableResult
    func change(_ subject: UUID? = nil, _ work: Work) async -> ServerRefusal? {
        if let subject, !saving.insert(subject).inserted { return nil }
        defer { if let subject { saving.remove(subject) } }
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

    private func refuse(_ message: String, about subject: UUID? = nil) {
        failure = Failure(subject: subject, message: message)
    }

    func addAction() async {
        failure = nil
        let title: Title
        do { title = try Title(draftTitle) } catch { return refuse(error.reason) }
        let action = Action(
            title: title, doDate: day, priority: draftPriority, link: draftProject.map { .project($0) } ?? .none)
        let refusal = await change { (repository, _) async throws(ServerRefusal) in try await repository.create(action) }
        if refusal == nil { (draftTitle, draftPriority, draftProject) = ("", .p2, nil) }
    }

    func toggleDone(_ action: Action) async {
        await change(action.id.uuid) { (repository, today) async throws(ServerRefusal) in
            if action.isDone {
                try await repository.reopen(action.id)
            } else {
                try await repository.complete(action.id, on: today)
            }
        }
    }

    func move(_ action: Action, to day: Day) async {
        closePanels()
        await change(action.id.uuid) { (repository, _) async throws(ServerRefusal) in
            try await repository.reschedule(action.id, to: day)
        }
    }

    func toggleStar(_ action: Action) async {
        failure = nil
        guard var entry = snapshot?.entry else { return }
        do throws(DailyEntry.Refused) { try entry.toggleStar(action) } catch {
            return refuse(
                error == .threeAlready ? "Three is the most for one day." : "Only this day’s Actions can be starred.",
                about: action.id.uuid)
        }
        await save(entry, about: action.id.uuid)
    }

    func saveReflection() async {
        guard var entry = snapshot?.entry, entry.reflection != draftReflection else { return }
        entry.reflect(draftReflection)
        await save(entry, about: nil)
    }

    private func save(_ entry: DailyEntry, about subject: UUID?) async {
        await change(subject) { (repository, _) async throws(ServerRefusal) in try await repository.save(entry) }
    }

    func numberText(for tracker: Tracker) -> String {
        if let draft = draftNumbers[tracker.id] { return draft }
        return if case .number(let text) = snapshot?.values[tracker.id] { text } else { "" }
    }

    /// An error follows the text, but a new one waits for the save, so that half a number is not an error.
    func typeNumber(_ text: String, for tracker: Tracker, decimals: Int) {
        guard text != numberText(for: tracker) else { return }
        draftNumbers[tracker.id] = text
        guard trackerErrors[tracker.id] != nil else { return }
        do throws(Tracker.Invalid) {
            _ = try Tracker.number(from: text, decimals: decimals)
            trackerErrors[tracker.id] = nil
        } catch { trackerErrors[tracker.id] = error.reason }
    }

    func saveNumber(_ tracker: Tracker, decimals: Int) async {
        guard let draft = draftNumbers[tracker.id] else { return }
        do throws(Tracker.Invalid) {
            let value = try Tracker.number(from: draft, decimals: decimals)
            trackerErrors[tracker.id] = nil
            if value == snapshot?.values[tracker.id] { draftNumbers[tracker.id] = nil } else { await record(value, for: tracker) }
        } catch { trackerErrors[tracker.id] = error.reason }
    }

    func record(_ value: TrackedValue?, for tracker: Tracker) async {
        let day = day
        if value == nil { (trackerErrors[tracker.id], draftNumbers[tracker.id]) = (nil, "") }
        let draft = draftNumbers[tracker.id]
        await change { (repository, today) async throws(ServerRefusal) in
            try await repository.record(value, for: tracker.id, on: day, today: today)
        }
        // What was typed during the save is not saved yet.
        if draftNumbers[tracker.id] == draft { draftNumbers[tracker.id] = nil }
    }

    // MARK: Reviews

    /// Changes the open week's review, with the typed notes.
    func changeReview(_ edit: (inout WeeklyReview) -> Void) async {
        guard var review = week?.review else { return }
        review.write(draftNotes)
        edit(&review)
        guard review != week?.review else { return }
        await change { (repository, _) async throws(ServerRefusal) in try await repository.save(review) }
    }

    func changeAnnual(_ edit: (inout AnnualReview) -> Void = { _ in }) async {
        guard let stored = year?.review else { return }
        var review = draftAnnual
        edit(&review)
        guard review != stored else { return }
        await change { (repository, _) async throws(ServerRefusal) in try await repository.save(review) }
    }

    /// Saves review text when its screen or drawer closes.
    private func saveText() {
        if let review = week?.review, !review.isComplete, review.notes != draftNotes, conflict == nil {
            Task { await changeReview { _ in } }
        }
        if let review = year?.review, !review.isComplete, isAnnualDirty(against: review), conflict == nil {
            Task { await changeAnnual() }
        }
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
