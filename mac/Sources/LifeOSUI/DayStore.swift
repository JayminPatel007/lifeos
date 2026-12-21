import LifeOSDomain
import Observation

/// The Day screen's application service: it loads the day, passes what the
/// user does to the domain and the server, and keeps what is typed.
@Observable @MainActor
public final class DayStore {
    public enum Zone: String, CaseIterable, Sendable {
        case focus = "Focus Zone", alignment = "Alignment Zone", cycles = "Cycles", knowledge = "Knowledge"
    }

    private let repository: any LifeOSRepository
    private let clock: () -> Day

    private(set) var today: Day
    private(set) var day: Day
    private(set) var snapshot: DaySnapshot?
    private(set) var isUnreachable = false
    /// Why the first load failed.
    private(set) var loadFailure: String?
    /// What went wrong with the last change, and which Action it was about.
    private(set) var failure: (action: RecordID<Action>?, message: String)?
    private(set) var saving: Set<RecordID<Action>> = []
    private(set) var trackerErrors: [RecordID<Tracker>: String] = [:]

    var selection: RecordID<Action>?
    var zone = Zone.focus
    var theme: Theme
    var draftTitle = ""
    var draftPriority = Priority.p2
    var draftProject: RecordID<Project>?
    var draftReflection = ""
    var draftNumbers: [RecordID<Tracker>: String] = [:]

    public init(repository: any LifeOSRepository, theme: Theme = .dark, clock: @escaping () -> Day) {
        self.repository = repository
        self.clock = clock
        self.theme = theme
        let now = clock()
        today = now
        day = now
    }

    var plan: DayPlan? { snapshot.map(DayPlan.init) }

    // MARK: Loading

    public func load() async {
        let wanted = day
        do {
            let fresh = try await repository.snapshot(of: wanted, today: today)
            guard wanted == day else { return }
            let isNewDay = snapshot?.day != wanted
            // Keeps a reflection that is typed but not saved.
            if isNewDay || draftReflection == snapshot?.entry.reflection { draftReflection = fresh.entry.reflection }
            draftNumbers = fresh.values.compactMapValues { if case .number(let text) = $0 { text } else { nil } }
                .merging(draftNumbers.filter { trackerErrors[$0.key] != nil }) { $1 }
            snapshot = fresh
            (isUnreachable, loadFailure) = (false, nil)
        } catch {
            guard wanted == day else { return }
            isUnreachable = error.reason == .unreachable
            loadFailure = error.message
        }
    }

    /// Reloads when the server comes back or the date changes. The app
    /// calls this once a second.
    public func tick() async {
        let now = clock()
        if now != today {
            let wasToday = day == today
            today = now
            if wasToday { day = now }
            await load()
        } else if isUnreachable {
            await load()
        }
    }

    func open(_ day: Day) {
        guard day != self.day else { return }
        self.day = day
        (selection, failure, trackerErrors, draftNumbers, loadFailure) = (nil, nil, [:], [:], nil)
        snapshot = nil
        Task { await load() }
    }

    // MARK: Changing

    func addAction() async {
        failure = nil
        let title: Title
        do { title = try Title(draftTitle) } catch {
            failure = (nil, error == .empty ? "Title is required" : "Title is longer than \(Title.maxCharacters) characters")
            return
        }
        let action = Action(
            title: title, doDate: day, priority: draftPriority, link: draftProject.map { .project($0) } ?? .none)
        do {
            try await repository.create(action)
            (draftTitle, draftPriority, draftProject) = ("", .p2, nil)
        } catch { fail(error) }
        await load()
    }

    func toggleDone(_ action: Action) async {
        await change(action) { (repository, today) async throws(ServerRefusal) in
            if action.isDone {
                try await repository.reopen(action.id)
            } else {
                try await repository.complete(action.id, on: today)
            }
        }
    }

    func move(_ action: Action, to day: Day) async {
        await change(action) { (repository, _) async throws(ServerRefusal) in try await repository.reschedule(action.id, to: day) }
    }

    private func change(
        _ action: Action, _ work: (any LifeOSRepository, Day) async throws(ServerRefusal) -> Void
    ) async {
        guard saving.insert(action.id).inserted else { return }
        failure = nil
        do { try await work(repository, today) } catch { fail(error, about: action.id) }
        await load()
        saving.remove(action.id)
    }

    func toggleStar(_ action: Action) async {
        failure = nil
        guard var entry = snapshot?.entry else { return }
        do throws(DailyEntry.Refused) { try entry.toggleStar(action) } catch {
            switch error {
            case .threeAlready: failure = (action.id, "Three is the most for one day.")
            case .notOnThisDay: failure = (action.id, "Only this day’s Actions can be starred.")
            }
            return
        }
        await save(entry, about: action.id)
    }

    func saveReflection() async {
        guard var entry = snapshot?.entry, entry.reflection != draftReflection else { return }
        entry.reflect(draftReflection)
        await save(entry, about: nil)
    }

    private func save(_ entry: DailyEntry, about action: RecordID<Action>?) async {
        do { try await repository.save(entry) } catch { fail(error, about: action) }
        await load()
    }

    func saveNumber(_ tracker: Tracker, decimals: Int) async {
        do throws(Tracker.Invalid) {
            let value = try Tracker.number(from: draftNumbers[tracker.id] ?? "", decimals: decimals)
            trackerErrors[tracker.id] = nil
            if value != snapshot?.values[tracker.id] { await record(value, for: tracker) }
        } catch { trackerErrors[tracker.id] = error.reason }
    }

    func record(_ value: TrackedValue?, for tracker: Tracker) async {
        failure = nil
        do { try await repository.record(value, for: tracker.id, on: day, today: today) } catch { fail(error) }
        await load()
    }

    private func fail(_ refusal: ServerRefusal, about action: RecordID<Action>? = nil) {
        failure = (action, refusal.message)
    }
}
