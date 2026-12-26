/// A row that something needs doing about.
public enum Gap: Equatable, Sendable, Identifiable {
    case stalledProject(Project)
    case unplannedGoal(Goal)
    /// It comes on no day by itself, and has not been done for four weeks.
    case idleRoutine(Routine, reason: String)
    case aspirationWithoutGoal(LifeAspiration, reason: String)

    public var id: String {
        switch self {
        case .stalledProject(let p): p.id.text
        case .unplannedGoal(let g): g.id.text
        case .idleRoutine(let r, _): r.id.text
        case .aspirationWithoutGoal(let a, _): a.id.text
        }
    }
    public var title: String {
        switch self {
        case .stalledProject(let p): p.title
        case .unplannedGoal(let g): g.title
        case .idleRoutine(let r, _): r.title
        case .aspirationWithoutGoal(let a, _): a.title
        }
    }
    public var reason: String {
        switch self {
        case .stalledProject: "No next Action"
        case .unplannedGoal: "Nothing planned"
        case .idleRoutine(_, let reason), .aspirationWithoutGoal(_, let reason): reason
        }
    }
    public var target: Day? {
        switch self {
        case .stalledProject(let p): p.target
        case .unplannedGoal(let g): g.target
        case .idleRoutine, .aspirationWithoutGoal: nil
        }
    }

    /// Which ones a count is of, so that the count can open the list of them.
    public enum Scope: Equatable, Sendable {
        case all, aspiration(RecordID<LifeAspiration>), aspirationsWithoutGoal
        /// The Projects and the Routines that nothing happens in, which the weekly review asks about.
        case standingStill
    }
}

/// What gets something planned for a Goal, by what the Goal has.
public enum NextStep: Equatable, Sendable {
    case addAction(Project)
    case activate(Project), resume(Routine)
    /// Its Routine is active, and comes on no day by itself.
    case setDays(Routine)
    case addProject

    public var title: String {
        switch self {
        case .addAction: "Add an Action"
        // The Goal is what the button is beside, so it has to say that this is about another thing.
        case .activate(let project): "Activate \(project.title)"
        case .resume(let routine): "Resume \(routine.title)"
        case .setDays: "Set days"
        case .addProject: "Add a Project"
        }
    }
    /// What it is about, where the title does not say it.
    public var subject: String? {
        switch self {
        case .addAction(let project): project.title
        case .setDays(let routine): routine.title
        case .activate, .resume, .addProject: nil
        }
    }
}

/// The open Actions of a Project or a Goal, told apart in the one way that every screen counts them.
public struct OpenWork: Equatable, Sendable {
    /// By day: from today on, and what waits for someone else since before.
    public let ahead: [Action]
    /// By day. Their Do Date has passed, and they wait for no one.
    public let overdue: [Action]

    init(_ open: [Action], overdue: [Action]) {
        let late = Set(overdue.map(\.id))
        (self.overdue, ahead) = (open.filter { late.contains($0.id) }, open.filter { !late.contains($0.id) })
    }
    public var isEmpty: Bool { ahead.isEmpty && overdue.isEmpty }
    /// The one to name.
    public var next: Action? { ahead.first ?? overdue.first }
    /// How many there are beside `next`. What a Routine will bring is not counted, because it keeps coming.
    private var more: Int { ahead.count { !$0.isExpected && $0.id != next?.id } }
    private var late: Int { overdue.count { $0.id != next?.id } }

    /// What follows the name of `next`, such as "and 2 more" and ", 1 overdue". `isShort` has "+2" for the first.
    public func rest(isShort: Bool = false) -> (more: String, overdue: String) {
        let and = isShort ? "+" : "and "
        let first = more == 0 ? "" : isShort ? "+\(more)" : "and \(more) more"
        return (first, late == 0 ? "" : "\(more == 0 ? and : ", ")\(late)\(ahead.isEmpty && !isShort ? " more" : "") overdue")
    }
}

/// What every screen shares: what serves what, and what there is to do.
public struct LifeData: Equatable, Sendable {
    public let today: Day
    public let alignment: Alignment
    /// Every open Action, the ones that were on a day lately or in the open week, and the
    /// ones that Routines will bring in the next half year.
    public let actions: [Action]
    /// Those of `actions` that are success Actions of their Do Date.
    public let success: Set<RecordID<Action>>
    /// Every one there is, by start. No two share a day.
    public let duoCycles: [DuoCycle]
    /// The ones that were ever saved.
    public private(set) var duoCycleReviews: [RecordID<DuoCycle>: DuoCycleReview]
    /// Active ones in order, then archived ones.
    public let trackers: [Tracker]
    public let topics: [Topic]
    /// By title, for the names of the ones that Actions put to use.
    public let neuroBits: [NeuroBitSummary]
    /// By name, for the ones that Actions are about.
    public let people: [Person]
    /// Newest first.
    public let notables: [Notable]
    /// For each Project and Routine, the Action that was done last, latest first.
    public let lastDone: [Action]
    /// The Trackers over the four weeks up to today.
    public let recentTrackers: RecentTrackers?
    /// Earliest target first, then Routines that are never done, then Life Aspirations with no active Goal.
    public private(set) var gaps: [Gap] = []

    /// Screens ask about these for every row, so they are looked up once. Each list is by day.
    private let served: [RecordID<Action>: RecordID<Goal>]
    private let openByGoal: [RecordID<Goal>: [Action]]
    private let openByProject: [RecordID<Project>: [Action]]

    public init(
        today: Day, alignment: Alignment, actions: [Action], success: Set<RecordID<Action>> = [], duoCycles: [DuoCycle] = [],
        duoCycleReviews: [DuoCycleReview] = [], trackers: [Tracker] = [], topics: [Topic] = [],
        neuroBits: [NeuroBitSummary] = [], people: [Person] = [], notables: [Notable] = [], lastDone: [Action] = [], recentTrackers: RecentTrackers? = nil
    ) {
        let actions = actions + Self.expected(after: today, alignment, actions)
        (self.today, self.alignment, self.actions) = (today, alignment, actions)
        self.duoCycles = duoCycles.sorted { $0.start < $1.start }
        self.duoCycleReviews = Dictionary(uniqueKeysWithValues: duoCycleReviews.map { ($0.cycle, $0) })
        (self.trackers, self.topics, self.notables, self.success) = (trackers, topics, notables, success)
        (self.lastDone, self.recentTrackers, self.neuroBits, self.people) = (lastDone, recentTrackers, neuroBits, people)
        var served: [RecordID<Action>: RecordID<Goal>] = [:]
        var byGoal: [RecordID<Goal>: [Action]] = [:], byProject: [RecordID<Project>: [Action]] = [:]
        for action in actions.sorted(by: { ($0.doDate, $0.priority, $0.title.text) < ($1.doDate, $1.priority, $1.title.text) }) {
            let goal = alignment.goal(servedBy: action)?.id
            served[action.id] = goal
            guard action.isOpen else { continue }
            if let goal { byGoal[goal, default: []].append(action) }
            if case .project(let project) = action.link { byProject[project, default: []].append(action) }
        }
        (self.served, openByGoal, openByProject) = (served, byGoal, byProject)
        gaps = findGaps()
    }

    public var activeTrackers: [Tracker] { trackers.filter { !$0.isArchived } }

    // MARK: DuoCycles

    /// The DuoCycle that holds today.
    public var duoCycle: DuoCycle? { duoCycles.first { $0.contains(today) } }
    /// The first one that has not begun.
    public var nextDuoCycle: DuoCycle? { plannedDuoCycles.first }
    /// The ones that have not begun.
    public var plannedDuoCycles: [DuoCycle] { duoCycles.filter { $0.isAhead(of: today) } }
    /// The ones that are over.
    public var pastDuoCycles: [DuoCycle] { duoCycles.filter { $0.lastDay < today } }
    /// An empty one until something is written.
    public func review(of cycle: RecordID<DuoCycle>) -> DuoCycleReview { duoCycleReviews[cycle] ?? DuoCycleReview(cycle: cycle) }
    /// Takes what the server stored in a save, before everything is read again.
    public mutating func didStore(_ review: DuoCycleReview) {
        if review.version >= self.review(of: review.cycle).version { duoCycleReviews[review.cycle] = review }
    }
    /// What Trackers can go over week by week, the present last. `nil` there is a present without a DuoCycle.
    public var trackerCycles: [DuoCycle?] { pastDuoCycles + [duoCycle] }
    /// Where a new one goes when nobody says: right after the last one there is, or on the next Monday.
    public var nextDuoCycleStart: Day {
        max(duoCycles.last.map { $0.lastDay.adding(1) } ?? today, today.adding(6).monday)
    }

    // MARK: Actions

    public func done(on day: Day) -> [Action] { actions.filter { $0.completedOn == day } }
    /// Without missed ones that were off every list already, which a dropped Goal takes along.
    public func dropped(on day: Day) -> [Action] { actions.filter { $0.droppedOn == day && !hasComeAgain($0, by: day) } }
    /// Actions of `day` that are not done. A past day has the ones that were open when it ended.
    public func open(on day: Day) -> [Action] { actions.filter { !$0.isDone(by: day) && $0.isOn(day) } }
    /// Open Actions of a past day. One that a Routine with days has brought
    /// again since is left out, so that missed days do not pile up, also when the newer one was dropped.
    public var overdue: [Action] { actions.filter { $0.isOverdue(on: today) && !hasComeAgain($0, by: today) } }

    /// How many Actions `day` has to do, today or later: the open ones, with the ones that a Routine will bring.
    /// Today's own do not include the Backlog. One that waits counts only as a success Action, as Day lists it.
    public func plannedCount(on day: Day) -> Int {
        actions.count { $0.isOpen && $0.doDate == day && (!$0.isWaiting || success.contains($0.id)) }
    }

    /// What the end of `day` leaves to decide on: open Actions that wait for no one. For today, the Backlog too.
    public func stillOpen(after day: Day) -> [Action] {
        guard day == today else { return overdue.filter { $0.doDate == day } }
        return actions.filter { $0.isOpen && !$0.isWaiting && $0.doDate == today } + overdue
    }

    /// Every open Action that waits for someone else, whatever its Do Date, the longest wait first.
    public var waiting: [Action] {
        let ordered = Self.inOrder(actions.filter(\.isWaiting))
        return Dictionary(grouping: ordered) { $0.waitingSince! }.sorted { $0.key < $1.key }.flatMap(\.value)
    }

    /// Whether a Routine with days has brought `action` again since, up to `day`.
    private func hasComeAgain(_ action: Action, by day: Day) -> Bool {
        guard case .routine(let id) = action.link, alignment.routine(id)?.days.isEmpty == false else { return false }
        return actions.contains { $0.link == action.link && $0.doDate > action.doDate && $0.doDate <= day }
    }

    /// The day whose list has an Action that a search found. The Backlog and what waits are on today, but for a
    /// missed one that its Routine has brought again.
    public func day(listing found: SearchResult.FoundAction) -> Day {
        if let over = found.completedOn ?? found.droppedOn { return over }
        let isReplaced = actions.first { $0.id == found.id }.map { !$0.isWaiting && hasComeAgain($0, by: today) } ?? false
        return isReplaced ? found.doDate : found.waitingSince == nil ? max(found.doDate, today) : today
    }

    /// The Goals and the open Actions whose title has every word of `typed`, or its start, best first. As equals, Goals to
    /// work on come first, then Actions by Do Date, then Goals that are over. A missed Action that no list shows is left out.
    public func goalsAndOpenActions(titled typed: String) -> [SearchResult.Hit] {
        func hit(_ goal: Goal) -> SearchResult.Hit { .init(item: .goal(goal.id, of: goal.aspiration, goal.status), title: goal.title) }
        let open = actions.filter { $0.isOpen && !$0.isExpected && !($0.isOverdue(on: today) && hasComeAgain($0, by: today)) }
        let byDay = Self.inOrder(open).sorted { $0.doDate < $1.doDate }.map { action in
            SearchResult.Hit(
                item: .action(.init(id: action.id, doDate: action.doDate, waitingSince: action.waitingSince)), title: action.title.text)
        }
        let goals = alignment.goals
        return CommandMatch.fitting(typed, in: goals.filter(\.isAhead).map(hit) + byDay + goals.filter { !$0.isAhead }.map(hit), title: \.title)
    }

    /// What `dropped` took off the lists, such as "Dropped, with 1 Project and 3 Actions".
    public func summary(of dropped: Dropped) -> String {
        let unseen = Set(actions.filter { hasComeAgain($0, by: today) }.map(\.id))
        let along = [
            (dropped.goal == nil ? 0 : dropped.projects.count, "Project"),
            (dropped.actions.count { !unseen.contains($0.id) }, "Action"),
        ].filter { $0.0 > 0 }.map { count, name in "\(count) \(name)\(count == 1 ? "" : "s")" }
        return along.isEmpty ? "Dropped" : "Dropped, with \(along.joined(separator: " and "))"
    }

    /// What `aspiration.change` does, such as "“Health” is inactive, and 2 Routines stop with it".
    public func summary(ofChanging aspiration: LifeAspiration) -> String {
        guard aspiration.isActive else { return "“\(aspiration.title)” is active again" }
        let stopped = alignment.routines.count { routine in
            routine.isActive && alignment.goals.contains { $0.id == routine.goal && $0.aspiration == aspiration.id && $0.isActive }
        }
        let along = stopped == 0 ? "" : ", and \(stopped == 1 ? "1 Routine stops" : "\(stopped) Routines stop") with it"
        return "“\(aspiration.title)” is inactive\(along)"
    }

    private static func expected(after today: Day, _ alignment: Alignment, _ stored: [Action]) -> [Action] {
        struct Slot: Hashable { let routine: RecordID<Routine>, day: Day }
        let taken = Set(
            stored.compactMap { action -> Slot? in
                if case .routine(let id) = action.link, !action.isDropped { Slot(routine: id, day: action.doDate) } else { nil }
            })
        let days = (1...182).map(today.adding)
        return alignment.routines.filter { !$0.days.isEmpty }
            .flatMap { routine in
                days.filter { routine.days.includes($0) && alignment.isRunning(routine, on: $0) && !taken.contains(Slot(routine: routine.id, day: $0)) }
                    .compactMap { Action(expectedOf: routine, on: $0) }
            }
    }

    public func serves(_ action: Action, _ goal: Goal) -> Bool { served[action.id] == goal.id }

    /// Open Actions for `goal` from today on, by day. One that waits is a plan too, also after its Do Date.
    public func planned(for goal: Goal) -> [Action] {
        (openByGoal[goal.id] ?? []).filter { !$0.isOverdue(on: today) }
    }
    /// The active Goals with nothing planned from today on in the week from `monday`, which Week marks as well.
    public func unplannedGoals(in monday: Day) -> [Goal] {
        let ahead = monday.week.filter { $0 >= today }
        let work = ahead.flatMap(open(on:)) + (ahead.contains(today) ? overdue : [])
        let served = Set(work.compactMap { alignment.goal(servedBy: $0)?.id })
        return ahead.isEmpty ? [] : alignment.activeGoals.filter { !served.contains($0.id) }
    }
    /// What is left to do for `goal`.
    public func work(for goal: Goal) -> OpenWork { listed(openByGoal[goal.id] ?? []) }
    /// What is left to do in `project`.
    public func work(in project: Project) -> OpenWork { listed(openByProject[project.id] ?? []) }
    /// Every Action of `project` but the dropped ones: what is left to do, and what is done, latest first.
    /// `stored` is from the server, for the ones done long ago. Where both have an Action, this has it as it is now.
    public func actions(in project: RecordID<Project>, stored: [Action]) -> (work: OpenWork, done: [Action]) {
        let known = Set(actions.map(\.id))
        let all = (actions + stored.filter { !known.contains($0.id) }).filter { $0.link == .project(project) }
        let done = all.filter(\.isDone).sorted { ($0.completedOn!, $0.doDate) > ($1.completedOn!, $1.doDate) }
        return (listed(Self.inOrder(all.filter(\.isOpen))), done)
    }
    /// Without missed ones that no list shows, because their Routine has brought another since.
    private func listed(_ open: [Action]) -> OpenWork {
        let late = open.filter { $0.isOverdue(on: today) }, shown = late.filter { !hasComeAgain($0, by: today) }
        let hidden = Set(late.map(\.id)).subtracting(shown.map(\.id))
        return OpenWork(open.filter { !hidden.contains($0.id) }, overdue: shown)
    }
    /// The Action that `routine` has today, open or done.
    public func todaysAction(of routine: Routine) -> Action? {
        actions.first { $0.link == .routine(routine.id) && $0.isOn(today) }
    }
    /// What a Routine does today.
    public enum RoutineState: Equatable, Sendable {
        case paused, dropped
        /// It stands still, because its Goal is not active.
        case waiting(Goal.Status)
        /// It stands still, because its Life Aspiration is inactive.
        case resting
        /// It comes from that day on.
        case starts(Day)
        case notAdded, added, done

        /// What the calendar says. `nil` when an Action can be added.
        public var text: String? {
            switch self {
            case .paused: "Paused"
            case .dropped: "Dropped"
            case .waiting(.notStarted): "Starts with the Goal"
            case .waiting: "Stopped with the Goal"
            case .resting: "Stopped with the Life Aspiration"
            case .starts(let day): "Starts \(day.short)"
            case .notAdded: nil
            case .added: "Added for today"
            case .done: "Done today"
            }
        }
    }
    public func state(of routine: Routine) -> RoutineState {
        switch routine.status {
        case .active: break
        case .paused: return .paused
        case .dropped: return .dropped
        }
        let goal = alignment.goal(routine.goal), own = routine.startsOn ?? today
        if let goal, goal.isAhead, alignment.aspiration(of: goal)?.isActive == false { return .resting }
        if let goal, !goal.isActive {
            guard goal.status == .notStarted, let start = goal.startsOn else { return .waiting(goal.status) }
            return .starts(max(start, own))
        }
        if own > today { return .starts(own) }
        return todaysAction(of: routine).map { $0.isDone ? .done : .added } ?? .notAdded
    }

    // MARK: What was last done

    public func lastDone(for goal: Goal) -> Action? { lastDone.first { alignment.goal(servedBy: $0)?.id == goal.id } }
    public func lastDone(in project: Project) -> Action? { lastDone.first { $0.link == .project(project.id) } }
    public func lastDone(of routine: Routine) -> Action? { lastDone.first { $0.link == .routine(routine.id) } }

    /// How often `routine` was done lately, such as "Done 9 times in the last 4 weeks". `nil` when it was not,
    /// because the day it was last done says that. It is no streak, so a missed day takes nothing away.
    public func timesDone(_ routine: Routine) -> String? {
        let days = RecentTrackers.days(until: today)
        let times = actions.count { $0.link == .routine(routine.id) && $0.completedOn.map(days.contains) == true }
        return times == 0 ? nil : "Done \(times == 1 ? "once" : "\(times) times") in the last \(RecentTrackers.weeks) weeks"
    }

    /// How close `goal` is to its number by `recent`, such as "8 of 20". `nil` without a number to reach.
    public func progress(of goal: Goal, in recent: RecentTrackers?) -> String? {
        guard goal.isAhead, let recent, let reach = goal.numberToReach, let tracker = trackers.first(where: { $0.id == goal.tracker })
        else { return nil }
        return recent.progress(of: tracker, to: reach, today: today)
    }
    /// What the Tracker of `goal` says in `recent`, such as "Beta users, 8 of 20" with a number to reach, and
    /// "Sleep 7.0 h, average of 25 days in the last 4 weeks" without. `nil` without a Tracker, and once the Goal is over.
    public func measure(of goal: Goal, in recent: RecentTrackers?) -> String? {
        guard goal.isAhead, let recent, let tracker = trackers.first(where: { $0.id == goal.tracker }) else { return nil }
        if let progress = progress(of: goal, in: recent) { return "\(tracker.name), \(progress)" }
        return recent.text(for: tracker, today: today)
    }

    /// The Actions of `routine` from today on, stored or expected.
    public func planned(of routine: Routine) -> [Action] {
        actions.filter { $0.link == .routine(routine.id) && $0.doDate >= today && !$0.isDropped }
    }
    public func done(for goal: Goal, in days: ClosedRange<Day>) -> Int {
        actions.count { $0.completedOn.map(days.contains) == true && serves($0, goal) }
    }

    /// Focus Zone order: priority, then Do Date, then time with untimed Actions last, then title.
    public static func inOrder(_ actions: [Action]) -> [Action] {
        func key(_ action: Action) -> (Priority, Day, Int, String, String) {
            (action.priority, action.doDate, action.time == nil ? 1 : 0, action.time?.text ?? "", action.title.text)
        }
        return actions.sorted { key($0) < key($1) }
    }
    /// The success Actions of one day: those with a time first, by time, and then as `inOrder`.
    public static func inSuccessOrder(_ actions: [Action]) -> [Action] {
        let ordered = inOrder(actions)
        return ordered.filter { $0.time != nil }.sorted { $0.time! < $1.time! } + ordered.filter { $0.time == nil }
    }

    /// The open ones that match, in order, and the ones done in the 30 days that end today, latest first.
    /// A dropped one is in neither.
    public func openAndDoneLately(_ matches: (Action) -> Bool) -> (open: [Action], done: [Action]) {
        let matching = actions.filter(matches)
        let done = matching.filter { $0.completedOn.map { $0 > today.adding(-30) } ?? false }
        return (Self.inOrder(matching.filter(\.isOpen)), done.sorted { $0.completedOn! > $1.completedOn! })
    }
    /// The NeuroBit that `action` puts to use.
    public func neuroBit(of action: Action) -> NeuroBitSummary? { neuroBits.first { $0.id == action.neuroBit } }
    /// Whom `action` is about.
    public func person(of action: Action) -> Person? { people.first { $0.id == action.person } }
    /// What follows "waiting": "on Priya Nair since 20 Jan", or "since 20 Jan" when it is about no one. `nil` for one that does not wait.
    public func wait(of action: Action) -> String? {
        action.waitingSince.map { since in
            "\(person(of: action).map { "on \($0.name) " } ?? "")since \(since.short(today: today))"
        }
    }

    // MARK: What is missing

    private func findGaps() -> [Gap] {
        let active = alignment.aspirations.filter(\.isActive)
        let goals = alignment.activeGoals
        let projects = alignment.projects.filter { project in
            project.isActive && work(in: project).isEmpty
                && alignment.goal(project.goal).flatMap(alignment.aspiration(of:))?.isActive == true
        }
        let unplanned = goals.filter { planned(for: $0).isEmpty }
        // A Goal with nothing planned has a button of its own, so its Routines are not listed beside it.
        // One without a Goal is upkeep, which no Goal misses.
        let idle = alignment.routines.filter { routine in
            goals.contains { $0.id == routine.goal } && !unplanned.contains { $0.id == routine.goal } && isIdle(routine)
        }
        return (projects.map(Gap.stalledProject) + unplanned.map(Gap.unplannedGoal)).sorted { $0.target! < $1.target! }
            + idle.map { routine in
                let last = lastDone(of: routine)?.completedOn
                return .idleRoutine(routine, reason: last.map { "Not done since \($0.short(today: today))" } ?? "Never done")
            }
            + active.filter { a in !goals.contains { $0.aspiration == a.id } }.map {
                Gap.aspirationWithoutGoal($0, reason: alignment.missingGoal(of: $0.id, today: today))
            }
    }

    /// Whether `routine` waits to be added by hand, and was not for four weeks. A newer one had no time to be.
    private func isIdle(_ routine: Routine) -> Bool {
        let begins = [routine.createdOn, routine.startsOn, alignment.goal(routine.goal)?.startsOn, lastDone(of: routine)?.completedOn]
        let since = begins.compactMap { $0 }.max()!
        return routine.isActive && routine.days.isEmpty && since <= today.adding(-7 * RecentTrackers.weeks)
            && !actions.contains { $0.isOpen && $0.link == .routine(routine.id) }
    }

    public func aspiration(of gap: Gap) -> RecordID<LifeAspiration>? {
        switch gap {
        case .stalledProject(let p): alignment.goal(p.goal)?.aspiration
        case .unplannedGoal(let g): g.aspiration
        case .idleRoutine(let r, _): alignment.goal(r.goal)?.aspiration
        case .aspirationWithoutGoal(let a, _): a.id
        }
    }
    public func gaps(_ scope: Gap.Scope) -> [Gap] {
        gaps.filter { gap in
            switch scope {
            case .all: true
            case .aspiration(let id): aspiration(of: gap) == id
            case .aspirationsWithoutGoal: if case .aspirationWithoutGoal = gap { true } else { false }
            case .standingStill:
                switch gap {
                case .stalledProject, .idleRoutine: true
                case .unplannedGoal, .aspirationWithoutGoal: false
                }
            }
        }
    }
    /// Whether making its Life Aspiration inactive answers `gap` as well as a new Goal does. One Goal fewer can be
    /// what was wanted. While another waits to begin, that is decided already.
    public func isSettledByResting(_ gap: Gap) -> Bool {
        guard case .aspirationWithoutGoal(let aspiration, _) = gap else { return false }
        return alignment.nextGoal(of: aspiration.id) == nil
    }
    /// Whether nothing is planned for `goal` although it is under way.
    public func isUnplanned(_ goal: Goal) -> Bool { gaps.contains(.unplannedGoal(goal)) }

    /// An active Project comes first, and of those one with no next Action. What was
    /// put on hold or paused was a choice, so it comes after what never began.
    public func nextStep(for goal: Goal) -> NextStep {
        let projects = alignment.projects.filter { $0.goal == goal.id }.sorted { $0.target < $1.target }
        let routines = alignment.routines.filter { $0.goal == goal.id }
        let active = projects.filter(\.isActive)
        if let project = active.first(where: { work(in: $0).isEmpty }) ?? active.first { return .addAction(project) }
        if let project = projects.first(where: { $0.status == .planned }) { return .activate(project) }
        if let routine = routines.first(where: { $0.isActive && $0.days.isEmpty }) { return .setDays(routine) }
        if let project = projects.first(where: { $0.status == .onHold }) { return .activate(project) }
        if let routine = routines.first(where: { $0.status == .paused }) { return .resume(routine) }
        return .addProject
    }

    // MARK: Notables

    public func notable(_ item: Notable.Item) -> Notable? { notables.first { $0.item == item } }
}
