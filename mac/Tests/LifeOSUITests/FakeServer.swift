import LifeOSDomain

/// A server in memory, which refuses a save over a newer version as the real one does.
///
/// `hold` keeps back the next request of a kind until `release`, so that a test decides what happens meanwhile.
/// What no test asks for yet refuses.
actor FakeServer {
    enum Request: Hashable { case saveCycle, saveTracker, saveBit, saveEntry, record, reschedule, rename, changeTogether, dropProject, life, search, createTopic }

    let today: Day
    private(set) var alignment: Alignment
    private(set) var actions: [Action]
    private(set) var cycle: DuoCycle?
    private(set) var trackers: [Tracker]
    private(set) var bits: [NeuroBit]
    private(set) var people: [Person]
    private(set) var topics: [Topic]
    private(set) var entries: [Day: DailyEntry]
    private(set) var values: [Day: [RecordID<Tracker>: TrackedValue]] = [:]
    private(set) var weeks: [Day: WeeklyReview] = [:]
    private(set) var years: [Int: AnnualReview] = [:]
    private(set) var cycleReviews: [RecordID<DuoCycle>: DuoCycleReview] = [:]

    private var toHold: Set<Request> = []
    private var held: [Request: [CheckedContinuation<Void, Never>]] = [:]

    init(
        today: Day, alignment: Alignment = Alignment(aspirations: [], goals: [], projects: [], routines: []),
        actions: [Action] = [], cycle: DuoCycle? = nil, trackers: [Tracker] = [], bits: [NeuroBit] = [],
        people: [Person] = [], topics: [Topic] = [], entries: [DailyEntry] = []
    ) {
        (self.today, self.alignment, self.actions) = (today, alignment, actions)
        (self.cycle, self.trackers, self.bits, self.people, self.topics) = (cycle, trackers, bits, people, topics)
        self.entries = Dictionary(uniqueKeysWithValues: entries.map { ($0.date, $0) })
    }

    /// Only in the list of their Project.
    private var doneLongAgo: [Action] = []
    func set(doneLongAgo: [Action]) { self.doneLongAgo = doneLongAgo }

    /// While it is away, it answers no ping, and renames, records, and writes nothing.
    var isAway = false
    func set(isAway: Bool) { self.isAway = isAway }

    func hold(_ request: Request) { toHold.insert(request) }
    /// How many requests of a kind wait now.
    func waiting(_ request: Request) -> Int { held[request]?.count ?? 0 }
    /// Lets the one go that has waited the longest.
    func release(_ request: Request) { if waiting(request) > 0 { held[request]?.removeFirst().resume() } }

    private func arrive(_ request: Request) async {
        guard toHold.remove(request) != nil else { return }
        await withCheckedContinuation { held[request, default: []].append($0) }
    }
    private func check(_ version: Int64, _ stored: Int64) throws(ServerRefusal) {
        if version != stored { throw ServerRefusal(.changedElsewhere, "Someone else changed this") }
    }
    /// Takes the star of an Action that leaves its day, which changes the entry of that day.
    private func takeStar(of id: RecordID<Action>) {
        for (day, entry) in entries where entry.isStarred(id) {
            entries[day] = DailyEntry(
                date: day, success: entry.success.filter { $0 != id }, reflection: entry.reflection, version: entry.version + 1)
        }
    }
    private func giveStar(to id: RecordID<Action>, at place: Int) {
        guard let day = actions.first(where: { $0.id == id })?.doDate else { return }
        let entry = entries[day] ?? DailyEntry(date: day)
        var success = entry.success
        success.insert(id, at: place)
        entries[day] = DailyEntry(date: day, success: success, reflection: entry.reflection, version: entry.version + 1)
    }
    /// Why it stores no reflection, notes, or review.
    private var textProblem: String?
    func refuseText(_ why: String?) { textProblem = why }
    private func mayWrite() throws(ServerRefusal) {
        if let textProblem { throw ServerRefusal(.refused, textProblem) }
        if isAway { throw ServerRefusal(.unreachable, "The fake server is away") }
    }
    private var refusal: ServerRefusal { ServerRefusal(.refused, "The fake server cannot do this") }
}

extension FakeServer: ScreenReader {
    func ping() async throws(ServerRefusal) { if isAway { throw ServerRefusal(.unreachable, "The fake server is away") } }
    func life(today: Day, week: Day) async throws(ServerRefusal) -> LifeData {
        await arrive(.life)
        return LifeData(
            today: today, alignment: alignment, actions: actions, duoCycles: cycle.map { [$0] } ?? [],
            duoCycleReviews: Array(cycleReviews.values), trackers: trackers, topics: topics, people: people)
    }
    func day(_ day: Day, in life: LifeData) async throws(ServerRefusal) -> DaySnapshot {
        DaySnapshot(life: life, day: day, entry: entries[day] ?? DailyEntry(date: day), values: values[day] ?? [:])
    }
    func week(_ monday: Day, in life: LifeData) async throws(ServerRefusal) -> WeekSnapshot {
        WeekSnapshot(
            life: life, monday: monday, review: weeks[monday] ?? WeeklyReview(week: monday), days: Array(repeating: .init(), count: 7),
            trackers: [])
    }
    func year(_ year: Int, in life: LifeData) async throws(ServerRefusal) -> YearSnapshot {
        YearSnapshot(
            life: life, review: years[year] ?? AnnualReview(year: year), actionsCompleted: 0, goalsCompleted: [], reviewsCompleted: 0,
            weeks: 0, trackers: [])
    }
    func trackerWeeks(of cycle: DuoCycle?, today: Day) async throws(ServerRefusal) -> TrackerWeeks { TrackerWeeks(of: cycle, [:]) }
    func knowledge() async throws(ServerRefusal) -> KnowledgeData {
        KnowledgeData(neuroBits: bits, people: people, interactions: [])
    }
    func actions(in project: RecordID<Project>) async throws(ServerRefusal) -> [Action] {
        if isAway { throw ServerRefusal(.unreachable, "The fake server is away") }
        return (actions + doneLongAgo).filter { $0.link == .project(project) }
    }
    /// Finds Actions by a part of the title.
    func search(_ query: String) async throws(ServerRefusal) -> SearchResult {
        await arrive(.search)
        if isAway { throw ServerRefusal(.unreachable, "The fake server is away") }
        let hits = actions.filter { $0.title.text.contains(query) }.map {
            SearchResult.Hit(item: .action(.init(id: $0.id, doDate: $0.doDate, completedOn: $0.completedOn)), title: $0.title.text)
        }
        return SearchResult(hits: hits, total: hits.count)
    }
    func completedReviews(in cycle: DuoCycle) async throws(ServerRefusal) -> Set<Day> { [] }
}

extension FakeServer: CycleRepository {
    func save(_ entry: DailyEntry) async throws(ServerRefusal) -> DailyEntry {
        await arrive(.saveEntry)
        try mayWrite()
        try check(entry.version, entries[entry.date]?.version ?? 0)
        let stored = DailyEntry(
            date: entry.date, success: entry.success, reflection: entry.reflection, version: entry.version + 1)
        entries[entry.date] = stored
        return stored
    }
    func save(_ cycle: DuoCycle, today: Day) async throws(ServerRefusal) {
        await arrive(.saveCycle)
        try check(cycle.version, self.cycle?.version ?? 0)
        self.cycle = DuoCycle(id: cycle.id, start: cycle.start, priorities: cycle.priorities, version: cycle.version + 1)
    }
    func save(_ review: WeeklyReview) async throws(ServerRefusal) -> WeeklyReview {
        try mayWrite()
        try check(review.version, weeks[review.week]?.version ?? 0)
        let stored = WeeklyReview(
            week: review.week, done: review.done, notes: review.notes, isComplete: review.isComplete, version: review.version + 1)
        weeks[review.week] = stored
        return stored
    }
    func save(_ review: DuoCycleReview, today: Day) async throws(ServerRefusal) -> DuoCycleReview {
        try mayWrite()
        try check(review.version, cycleReviews[review.cycle]?.version ?? 0)
        let stored = DuoCycleReview(cycle: review.cycle, notes: review.notes, isComplete: review.isComplete, version: review.version + 1)
        cycleReviews[review.cycle] = stored
        return stored
    }
    func save(_ review: AnnualReview) async throws(ServerRefusal) -> AnnualReview {
        try mayWrite()
        try check(review.version, years[review.year]?.version ?? 0)
        let stored = AnnualReview(
            year: review.year, highlights: review.highlights, lessons: review.lessons, nextFocus: review.nextFocus,
            isComplete: review.isComplete, version: review.version + 1)
        years[review.year] = stored
        return stored
    }
    func create(_ cycle: DuoCycle) async throws(ServerRefusal) {
        guard self.cycle == nil else { throw refusal }
        self.cycle = DuoCycle(id: cycle.id, start: cycle.start, priorities: cycle.priorities, version: 1)
    }
    func remove(_ cycle: DuoCycle, today: Day) async throws(ServerRefusal) {
        try check(cycle.version, self.cycle?.version ?? 0)
        guard cycle.isAhead(of: today) else { throw refusal }
        self.cycle = nil
    }
}

extension FakeServer: TrackerRepository {
    /// Moving one shifts others, and each that shifts goes up one version.
    func save(_ tracker: Tracker) async throws(ServerRefusal) {
        await arrive(.saveTracker)
        guard let stored = trackers.first(where: { $0.id == tracker.id }) else { throw refusal }
        var active = trackers.filter { $0.id != tracker.id && !$0.isArchived }
        let archived = trackers.filter { $0.id != tracker.id && $0.isArchived } + (tracker.isArchived ? [tracker] : [])
        if !tracker.isArchived {
            guard (0...active.count).contains(tracker.position) else { throw refusal }
            active.insert(tracker, at: tracker.position)
        }
        try check(tracker.version, stored.version)
        let before = Dictionary(uniqueKeysWithValues: trackers.map { ($0.id, $0) })
        trackers = (active.enumerated().map { $1.with(position: $0) } + archived).map { next in
            guard next != before[next.id] else { return next }
            return Tracker(
                id: next.id, name: next.name, kind: next.kind, isArchived: next.isArchived, position: next.position,
                version: next.version + 1)
        }
    }
    func define(_ tracker: Tracker) async throws(ServerRefusal) { throw refusal }
    func record(_ value: TrackedValue?, for tracker: RecordID<Tracker>, on day: Day, today: Day) async throws(ServerRefusal) {
        await arrive(.record)
        if isAway { throw ServerRefusal(.unreachable, "The fake server is away") }
        values[day, default: [:]][tracker] = value
    }
}

extension FakeServer: ActionRepository {
    func reschedule(_ id: RecordID<Action>, to day: Day, today: Day) async throws(ServerRefusal) {
        await arrive(.reschedule)
        guard let index = actions.firstIndex(where: { $0.id == id }) else { throw refusal }
        actions[index] = actions[index].moved(to: day, today: today)
        takeStar(of: id)
    }
    func planRoutines(today: Day) async throws(ServerRefusal) {}
    func create(_ action: Action) async throws(ServerRefusal) { actions.append(action) }
    func complete(_ id: RecordID<Action>, on day: Day) async throws(ServerRefusal) {
        try change(id) {
            Action(id: id, title: $0.title, doDate: $0.doDate, priority: $0.priority, completedOn: day, time: $0.time, details: $0.details)
        }
    }
    func reopen(_ id: RecordID<Action>) async throws(ServerRefusal) { throw refusal }
    func drop(_ id: RecordID<Action>, on day: Day) async throws(ServerRefusal) { throw refusal }
    func change(_ ids: [RecordID<Action>], _ change: SharedChange, today: Day) async throws(ServerRefusal) -> [ActionBefore] {
        await arrive(.changeTogether)
        if isAway { throw ServerRefusal(.unreachable, "The fake server is away") }
        // All of them or none.
        let chosen = actions.filter { ids.contains($0.id) }
        guard chosen.count == ids.count, chosen.allSatisfy(\.isOpen) else { throw refusal }
        var before: [ActionBefore] = []
        for action in chosen {
            let star = entries[action.doDate]?.success.firstIndex(of: action.id)
            switch change {
            case .move(let day):
                before.append(ActionBefore(action.id, .on(action.doDate), star: star))
                try self.change(action.id) { $0.moved(to: day, today: today) }
            case .complete(let day):
                before.append(ActionBefore(action.id, .open))
                try self.change(action.id) { Self.over($0, done: day) }
            case .drop(let day):
                before.append(ActionBefore(action.id, .open, star: star))
                try self.change(action.id) { Self.over($0, dropped: day) }
            }
        }
        if case .complete = change { return before }
        for id in ids { takeStar(of: id) }
        return before
    }
    func takeBack(_ before: [ActionBefore], today: Day) async throws(ServerRefusal) {
        if isAway { throw ServerRefusal(.unreachable, "The fake server is away") }
        for before in before {
            try change(before.id) {
                if case .on(let day) = before.was { $0.moved(to: day, today: today) } else { Self.over($0) }
            }
        }
        for before in before.sorted(by: { ($0.star ?? 0) < ($1.star ?? 0) }) {
            if let star = before.star { giveStar(to: before.id, at: star) }
        }
    }
    /// With neither, it is open.
    private static func over(_ action: Action, done: Day? = nil, dropped: Day? = nil) -> Action {
        Action(
            id: action.id, title: action.title, doDate: action.doDate, priority: action.priority, completedOn: done, droppedOn: dropped,
            link: action.link, time: action.time, details: action.details)
    }
    func rename(_ id: RecordID<Action>, to title: Title) async throws(ServerRefusal) {
        await arrive(.rename)
        if isAway { throw ServerRefusal(.unreachable, "The fake server is away") }
        try change(id) { Action(id: id, title: title, doDate: $0.doDate, priority: $0.priority, time: $0.time, details: $0.details) }
    }
    func prioritize(_ id: RecordID<Action>, _ priority: Priority) async throws(ServerRefusal) {
        try change(id) {
            Action(
                id: $0.id, title: $0.title, doDate: $0.doDate, priority: priority, completedOn: $0.completedOn, droppedOn: $0.droppedOn,
                link: $0.link, neuroBit: $0.neuroBit, topics: $0.topics, time: $0.time, passedDays: $0.passedDays, details: $0.details)
        }
    }
    func setTime(_ time: TimeOfDay?, of action: RecordID<Action>) async throws(ServerRefusal) {
        try change(action) { Action(id: $0.id, title: $0.title, doDate: $0.doDate, priority: $0.priority, time: time, details: $0.details) }
    }
    func setPerson(_ person: RecordID<Person>?, of action: RecordID<Action>) async throws(ServerRefusal) {
        try describe(action) { $0.person = person }
    }
    func setNote(_ note: String, of action: RecordID<Action>) async throws(ServerRefusal) {
        try describe(action) { $0.note = note }
    }
    func wait(_ action: RecordID<Action>, since day: Day?) async throws(ServerRefusal) {
        try describe(action) { $0.waitingSince = day }
    }
    func setDeadline(_ day: Day?, of action: RecordID<Action>) async throws(ServerRefusal) {
        try describe(action) { $0.deadline = day }
    }
    private func describe(_ id: RecordID<Action>, _ edit: (inout Action.Details) -> Void) throws(ServerRefusal) {
        try change(id) {
            var details = $0.details
            edit(&details)
            return Action(id: $0.id, title: $0.title, doDate: $0.doDate, priority: $0.priority, time: $0.time, details: details)
        }
    }
    private func change(_ id: RecordID<Action>, _ edit: (Action) -> Action) throws(ServerRefusal) {
        guard let index = actions.firstIndex(where: { $0.id == id }) else { throw refusal }
        actions[index] = edit(actions[index])
    }
    func link(_ id: RecordID<Action>, to project: RecordID<Project>?) async throws(ServerRefusal) {
        try change(id) {
            Action(
                id: $0.id, title: $0.title, doDate: $0.doDate, priority: $0.priority, link: project.map(Action.Link.project) ?? .none,
                time: $0.time, details: $0.details)
        }
    }
    func use(_ bit: RecordID<NeuroBit>?, for action: RecordID<Action>) async throws(ServerRefusal) { throw refusal }
    func setTopics(_ topics: [RecordID<Topic>], of action: RecordID<Action>) async throws(ServerRefusal) { throw refusal }
    func addToday(_ routine: RecordID<Routine>, today: Day) async throws(ServerRefusal) { throw refusal }
}

extension FakeServer: KnowledgeRepository {
    func save(_ bit: NeuroBit) async throws(ServerRefusal) -> NeuroBit {
        await arrive(.saveBit)
        guard let index = bits.firstIndex(where: { $0.id == bit.id }) else { throw refusal }
        try check(bit.version, bits[index].version)
        bits[index] = NeuroBit(
            id: bit.id, title: bit.title, kind: bit.kind, url: bit.url, body: bit.body, topics: bit.topics,
            version: bit.version + 1)
        return bits[index]
    }
    func create(_ topic: Topic) async throws(ServerRefusal) {
        await arrive(.createTopic)
        if isAway { throw ServerRefusal(.unreachable, "The fake server is away") }
        topics.append(topic)
    }
    func save(_ topic: Topic) async throws(ServerRefusal) { throw refusal }
    func create(_ bit: NeuroBit) async throws(ServerRefusal) { throw refusal }
    func create(_ person: Person) async throws(ServerRefusal) { throw refusal }
    func save(_ person: Person) async throws(ServerRefusal) { throw refusal }
    func add(_ interaction: Interaction) async throws(ServerRefusal) { throw refusal }
    func edit(_ interaction: Interaction) async throws(ServerRefusal) { throw refusal }
    func mark(_ notable: Notable) async throws(ServerRefusal) { throw refusal }
    func setNote(_ note: String, of notable: RecordID<Notable>) async throws(ServerRefusal) { throw refusal }
    func unmark(_ notable: RecordID<Notable>) async throws(ServerRefusal) { throw refusal }
}

extension FakeServer: AlignmentRepository {
    func pillars() async throws(ServerRefusal) -> PillarsAndPurpose { PillarsAndPurpose() }
    func save(_ pillars: PillarsAndPurpose) async throws(ServerRefusal) { throw refusal }
    func guidingPrinciples() async throws(ServerRefusal) -> GuidingPrinciples { GuidingPrinciples() }
    func save(_ principles: GuidingPrinciples) async throws(ServerRefusal) { throw refusal }
    func create(_ aspiration: LifeAspiration) async throws(ServerRefusal) { throw refusal }
    func set(isActive: Bool, of aspiration: RecordID<LifeAspiration>) async throws(ServerRefusal) {
        alignment = Alignment(
            aspirations: alignment.aspirations.map {
                $0.id != aspiration ? $0 : LifeAspiration(id: $0.id, title: $0.title, why: $0.why, isActive: isActive)
            }, goals: alignment.goals, projects: alignment.projects, routines: alignment.routines)
    }
    func create(_ goal: Goal) async throws(ServerRefusal) { throw refusal }
    func save(_ goal: Goal) async throws(ServerRefusal) { throw refusal }
    func create(_ project: Project) async throws(ServerRefusal) { throw refusal }
    func save(_ project: Project) async throws(ServerRefusal) { throw refusal }
    func create(_ routine: Routine) async throws(ServerRefusal) { throw refusal }
    func save(_ routine: Routine) async throws(ServerRefusal) { throw refusal }
    func set(_ status: Goal.Status, of goal: RecordID<Goal>) async throws(ServerRefusal) { change(goal, to: status) }
    func drop(_ goal: RecordID<Goal>, on day: Day) async throws(ServerRefusal) -> Dropped {
        guard let before = alignment.goal(goal)?.status, before != .dropped else { return Dropped() }
        var went: [Dropped] = []
        for project in alignment.projects where project.goal == goal && !project.isOver {
            went.append(try await drop(project.id, on: day))
        }
        change(goal, to: .dropped)
        return Dropped(goal: .init(goal, before), projects: went.flatMap(\.projects), actions: went.flatMap(\.actions))
    }
    func takeBack(_ dropped: Dropped) async throws(ServerRefusal) {
        if isAway { throw ServerRefusal(.unreachable, "The fake server is away") }
        if let goal = dropped.goal { change(goal.id, to: goal.status) }
        for project in dropped.projects { change(project.id, to: project.status) }
        if let routine = dropped.routine { change(routine.id, to: routine.status) }
        for item in dropped.actions {
            try change(item.id) { Action(id: $0.id, title: $0.title, doDate: $0.doDate, priority: $0.priority, link: $0.link) }
            if let star = item.star { giveStar(to: item.id, at: star) }
        }
    }
    func drop(_ project: RecordID<Project>, on day: Day) async throws(ServerRefusal) -> Dropped {
        await arrive(.dropProject)
        guard let before = alignment.projects.first(where: { $0.id == project })?.status, before != .dropped else { return Dropped() }
        change(project, to: .dropped)
        return Dropped(projects: [.init(project, before)], actions: try dropOpen(.project(project), on: day))
    }
    func drop(_ routine: RecordID<Routine>, on day: Day) async throws(ServerRefusal) -> Dropped {
        guard let before = alignment.routine(routine)?.status, before != .dropped else { return Dropped() }
        change(routine, to: .dropped)
        return Dropped(routine: .init(routine, before), actions: try dropOpen(.routine(routine), on: day))
    }
    private func dropOpen(_ link: Action.Link, on day: Day) throws(ServerRefusal) -> [Dropped.Item] {
        let open = actions.filter { $0.isOpen && $0.link == link }
        let went = open.map { action in
            Dropped.Item(action.id, star: entries[action.doDate]?.success.firstIndex(of: action.id))
        }
        for action in open {
            takeStar(of: action.id)
            try change(action.id) {
                Action(id: $0.id, title: $0.title, doDate: $0.doDate, priority: $0.priority, droppedOn: day, link: $0.link)
            }
        }
        return went
    }
    private func change(_ id: RecordID<Routine>, to status: Routine.Status) {
        alignment = Alignment(
            aspirations: alignment.aspirations, goals: alignment.goals, projects: alignment.projects,
            routines: alignment.routines.map {
                $0.id != id
                    ? $0
                    : Routine(
                        id: id, goal: $0.goal, title: $0.title, status: status, days: $0.days, startsOn: $0.startsOn,
                        createdOn: $0.createdOn)
            })
    }
    private func change(_ id: RecordID<Project>, to status: Project.Status) {
        alignment = Alignment(
            aspirations: alignment.aspirations, goals: alignment.goals,
            projects: alignment.projects.map {
                $0.id != id ? $0 : Project(id: id, goal: $0.goal, title: $0.title, target: $0.target, status: status)
            }, routines: alignment.routines)
    }
    private func change(_ id: RecordID<Goal>, to status: Goal.Status) {
        alignment = Alignment(
            aspirations: alignment.aspirations,
            goals: alignment.goals.map {
                $0.id != id ? $0 : Goal(id: id, aspiration: $0.aspiration, title: $0.title, target: $0.target, status: status, createdOn: $0.createdOn)
            }, projects: alignment.projects, routines: alignment.routines)
    }
    func set(_ status: Project.Status, of project: RecordID<Project>) async throws(ServerRefusal) { change(project, to: status) }
    func set(_ status: Routine.Status, of routine: RecordID<Routine>) async throws(ServerRefusal) { change(routine, to: status) }
    func setTopics(_ topics: [RecordID<Topic>], of goal: RecordID<Goal>) async throws(ServerRefusal) { throw refusal }
}

/// Keeps backups in memory. A test answers the question of a restore for it.
actor FakeBackups: BackupKeeper {
    nonisolated let isThere: Bool
    private var kept: [Backup]
    private var problem: BackupRefusal?
    /// How often it was asked for the list.
    private(set) var looks = 0
    private(set) var asked: [Backup.ID] = []
    private let answer: Restored

    init(_ kept: [Backup] = [], isThere: Bool = true, answer: Restored = .cancelled) {
        (self.kept, self.isThere, self.answer) = (kept, isThere, answer)
    }
    func fail(_ reason: String) { problem = BackupRefusal(reason) }

    func backups() async throws(BackupRefusal) -> [Backup] {
        looks += 1
        if let problem { throw problem }
        return kept
    }
    func backUp() async throws(BackupRefusal) -> Backup {
        if let problem { throw problem }
        let backup = Backup(id: "20270128-091200-manual", day: Day(iso: "2027-01-28")!, time: TimeOfDay(hour: 9, minute: 12)!, reason: "manual")
        kept.insert(backup, at: 0)
        return backup
    }
    func restore(_ id: Backup.ID) async throws(BackupRefusal) -> Restored {
        asked.append(id)
        if let problem { throw problem }
        return answer
    }
}
