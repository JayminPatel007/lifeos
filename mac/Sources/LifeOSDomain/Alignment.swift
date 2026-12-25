import Foundation

/// An id that cannot be mixed up with the id of another kind of record.
public struct RecordID<Record>: Hashable, Sendable {
    public let uuid: UUID
    public init(_ uuid: UUID = UUID()) { self.uuid = uuid }
    public init?(_ text: String) {
        guard let uuid = UUID(uuidString: text) else { return nil }
        self.uuid = uuid
    }
    public var text: String { uuid.uuidString.lowercased() }
}

/// 1 to 200 characters, with no space around them.
public struct Title: Hashable, Sendable {
    public static let maxCharacters = 200
    public let text: String

    public enum Invalid: Error, Equatable {
        case empty, tooLong
        public var reason: String {
            self == .empty ? "Title is required" : "Title is longer than \(maxCharacters) characters"
        }
    }

    public init(_ raw: String) throws(Invalid) {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty { throw .empty }
        if trimmed.unicodeScalars.count > Self.maxCharacters { throw .tooLong }
        text = trimmed
    }

    /// Why `text` cannot be a title, or `nil`. An empty field is not a mistake yet.
    public static func problem(with text: String) -> String? {
        if text.isEmpty { return nil }
        do { _ = try Title(text) } catch { return error.reason }
        return nil
    }
}

/// A status a record can move to, and the button that does it.
public struct Change<Status: Equatable & Sendable>: Equatable, Sendable {
    public let verb: String
    public let status: Status
}

public struct LifeAspiration: Identifiable, Equatable, Sendable {
    public let id: RecordID<LifeAspiration>
    public let title: String
    public let why: String
    public let isActive: Bool
    public init(id: RecordID<LifeAspiration>, title: String, why: String = "", isActive: Bool) {
        (self.id, self.title, self.why, self.isActive) = (id, title, why, isActive)
    }
    /// An inactive one asks for nothing. Its Goals, Projects, and Routines keep their status.
    public var change: Change<Bool> {
        isActive ? Change(verb: "Make inactive", status: false) : Change(verb: "Make active", status: true)
    }
}

public struct Goal: Identifiable, Equatable, Sendable {
    /// In the order of the tree.
    public enum Status: Int, Comparable, Sendable {
        case active, notStarted, completed, dropped
        public static func < (a: Status, b: Status) -> Bool { a.rawValue < b.rawValue }
        public var name: String {
            switch self {
            case .active: "Active"
            case .notStarted: "Not started"
            case .completed: "Completed"
            case .dropped: "Dropped"
            }
        }
    }

    public let id: RecordID<Goal>
    public let aspiration: RecordID<LifeAspiration>
    public let title: String
    public let target: Day
    public let status: Status
    public let topics: [RecordID<Topic>]
    public let createdOn: Day
    /// What measures it.
    public let tracker: RecordID<Tracker>?
    /// What the latest value of its Number Tracker counts toward, as exact decimal text.
    public let numberToReach: String?
    /// The day it becomes active by itself, or did.
    public let startsOn: Day?
    public init(
        id: RecordID<Goal>, aspiration: RecordID<LifeAspiration>, title: String, target: Day, status: Status,
        topics: [RecordID<Topic>] = [], createdOn: Day, tracker: RecordID<Tracker>? = nil, numberToReach: String? = nil,
        startsOn: Day? = nil
    ) {
        (self.id, self.aspiration, self.title, self.target, self.status, self.topics, self.createdOn) =
            (id, aspiration, title, target, status, topics, createdOn)
        (self.tracker, self.numberToReach) = (tracker, tracker == nil ? nil : numberToReach)
        self.startsOn = startsOn
    }
    /// The first day that something could be done for it.
    public var begins: Day { max(createdOn, startsOn ?? createdOn) }
    /// "Active", or "Starts 1 Mar" while it waits for that day.
    public func state(today: Day) -> String {
        status == .notStarted ? startsOn.map { "Starts \($0.short(today: today))" } ?? status.name : status.name
    }
    public var isActive: Bool { status == .active }
    /// Active, or not started yet.
    public var isAhead: Bool { isActive || status == .notStarted }
    public var changes: [Change<Status>] {
        switch status {
        case .notStarted: [Change(verb: "Activate", status: .active), Change(verb: "Drop", status: .dropped)]
        case .active: [Change(verb: "Complete", status: .completed), Change(verb: "Drop", status: .dropped)]
        case .completed, .dropped: [Change(verb: "Activate", status: .active)]
        }
    }
}

public struct Project: Identifiable, Equatable, Sendable {
    public enum Status: Sendable {
        case planned, active, onHold, completed, dropped
        public var name: String {
            switch self {
            case .planned: "Planned"
            case .active: "Active"
            case .onHold: "On hold"
            case .completed: "Completed"
            case .dropped: "Dropped"
            }
        }
    }
    public let id: RecordID<Project>
    public let goal: RecordID<Goal>
    public let title: String
    public let target: Day
    public let status: Status
    public init(id: RecordID<Project>, goal: RecordID<Goal>, title: String, target: Day, status: Status) {
        (self.id, self.goal, self.title, self.target, self.status) = (id, goal, title, target, status)
    }
    public var isActive: Bool { status == .active }
    /// Completed or dropped.
    public var isOver: Bool { status == .completed || status == .dropped }
    public var changes: [Change<Status>] {
        let activate = Change(verb: "Activate", status: Status.active), hold = Change(verb: "Hold", status: Status.onHold)
        let drop = Change(verb: "Drop", status: Status.dropped)
        return switch status {
        case .planned: [activate, hold, drop]
        case .active: [hold, Change(verb: "Complete", status: .completed), drop]
        case .onHold: [activate, drop]
        case .completed, .dropped: [activate]
        }
    }
}

public struct Routine: Identifiable, Equatable, Sendable {
    public enum Status: Sendable {
        case active, paused, dropped
    }
    public let id: RecordID<Routine>
    /// `nil` for upkeep, such as a chore. It never changes.
    public let goal: RecordID<Goal>?
    public let title: String
    public let status: Status
    /// The days it puts itself on the day's list. With none, each Action is added by hand.
    public let days: RoutineDays
    /// The first day it can come by itself. Its Goal may start later.
    public let startsOn: Day?
    public let createdOn: Day
    public init(
        id: RecordID<Routine>, goal: RecordID<Goal>?, title: String, status: Status, days: RoutineDays = .none,
        startsOn: Day? = nil, createdOn: Day
    ) {
        self.startsOn = startsOn
        (self.id, self.goal, self.title, self.status, self.days, self.createdOn) = (id, goal, title, status, days, createdOn)
    }
    public var isActive: Bool { status == .active }
    public var changes: [Change<Status>] {
        let resume = Change(verb: "Resume", status: Status.active), drop = Change(verb: "Drop", status: Status.dropped)
        return switch status {
        case .active: [Change(verb: "Pause", status: .paused), drop]
        case .paused: [resume, drop]
        case .dropped: [resume]
        }
    }
}

/// A Life Aspiration's color, given out in creation order and starting
/// again after the eighth.
public enum Hue: Int, CaseIterable, Sendable {
    case coral, indigo, violet, green, cyan, lime, rose, tan
    init(position: Int) { self = Self.allCases[position % Self.allCases.count] }
}

/// What every Action is for: Actions belong to Projects and Routines, those
/// to Goals, and Goals to Life Aspirations.
public enum FirstProject: Equatable, Sendable {
    case activate(Project, Goal), addProject(Goal), addGoal(LifeAspiration)
}

public struct Alignment: Equatable, Sendable {
    /// In creation order.
    public let aspirations: [LifeAspiration]
    /// By Life Aspiration in creation order, then by target. Every screen that lists
    /// Goals keeps this order, so that a Goal is found in the same place.
    public let goals: [Goal]
    public let projects: [Project]
    public let routines: [Routine]

    public init(aspirations: [LifeAspiration], goals: [Goal], projects: [Project], routines: [Routine]) {
        let place = Dictionary(uniqueKeysWithValues: aspirations.enumerated().map { ($1.id, $0) })
        self.goals = goals.sorted {
            (place[$0.aspiration] ?? .max, $0.target) < (place[$1.aspiration] ?? .max, $1.target)
        }
        (self.aspirations, self.projects, self.routines) = (aspirations, projects, routines)
    }

    public func goal(_ id: RecordID<Goal>?) -> Goal? { goals.first { $0.id == id } }

    public func routine(_ id: RecordID<Routine>) -> Routine? { routines.first { $0.id == id } }
    /// The Routines that serve no Goal, with the dropped ones last.
    public var upkeepRoutines: [Routine] {
        let upkeep = routines.filter { $0.goal == nil }
        return upkeep.filter { $0.status != .dropped } + upkeep.filter { $0.status == .dropped }
    }

    public func goal(servedBy action: Action) -> Goal? {
        switch action.link {
        case .none: nil
        case .project(let id): goal(projects.first { $0.id == id }?.goal)
        case .routine(let id): goal(routines.first { $0.id == id }?.goal)
        }
    }

    public func aspiration(_ id: RecordID<LifeAspiration>?) -> LifeAspiration? {
        aspirations.first { $0.id == id }
    }
    public func aspiration(of goal: Goal) -> LifeAspiration? { aspiration(goal.aspiration) }

    public func hue(of aspiration: RecordID<LifeAspiration>) -> Hue? {
        aspirations.firstIndex { $0.id == aspiration }.map(Hue.init(position:))
    }
    public func hue(of goal: Goal?) -> Hue? { goal.flatMap { hue(of: $0.aspiration) } }

    /// Active Goals of active Life Aspirations.
    public var activeGoals: [Goal] { goals.filter { $0.isActive && aspiration(of: $0)?.isActive == true } }

    /// What a priority of a DuoCycle or a new Routine can name: the active Goals, then the ones that are not started,
    /// because a plan for later weeks may be for a Goal that begins with them. `current` is there whatever became of it.
    public func goalsToChoose(with current: RecordID<Goal>? = nil) -> [Goal] {
        let ahead = goals.filter { $0.isAhead && aspiration(of: $0)?.isActive == true || $0.id == current }
        return ahead.filter(\.isActive) + ahead.filter { !$0.isActive }
    }

    /// A Goal, and the Projects under it that an Action can be for.
    public struct ProjectGroup: Equatable, Sendable {
        public let goal: Goal
        public let projects: [Project]
    }
    /// The active Projects under their Goals, with `current` also when it is not active.
    public func projectGroups(with current: RecordID<Project>? = nil) -> [ProjectGroup] {
        goals.map { goal in
            ProjectGroup(
                goal: goal, projects: projects.filter { $0.goal == goal.id && ($0.isActive || $0.id == current) })
        }.filter { !$0.projects.isEmpty }
    }

    /// What gets an Action to serve a Goal while no Project is active, by Goal. Without a Goal, what comes before one.
    public var firstProjects: [FirstProject] {
        let goals = goalsToChoose()
        if goals.isEmpty { return aspirations.filter(\.isActive).map { .addGoal($0) } }
        return goals.flatMap { goal in
            projects.filter { $0.goal == goal.id && $0.status == .planned }.map { .activate($0, goal) } + [.addProject(goal)]
        }
    }

    /// Whether `routine` will bring something on `day`, today or later, when it is one of its days. It stands still
    /// while its Goal or its Life Aspiration is not active, and before the start of either. Upkeep waits for neither.
    public func isRunning(_ routine: Routine, on day: Day) -> Bool {
        guard routine.isActive, day >= routine.startsOn ?? day else { return false }
        guard let id = routine.goal else { return true }
        guard let goal = goal(id), aspiration(of: goal)?.isActive == true else { return false }
        return goal.isActive || goal.status == .notStarted && goal.startsOn.map { $0 <= day } == true
    }

    /// The Goal to begin with when `aspiration` has no active one. One that starts by itself comes first.
    public func nextGoal(of aspiration: RecordID<LifeAspiration>) -> Goal? {
        goals.filter { $0.aspiration == aspiration && $0.status == .notStarted }
            .min { ($0.startsOn == nil ? 1 : 0, $0.startsOn ?? $0.target) < ($1.startsOn == nil ? 1 : 0, $1.startsOn ?? $1.target) }
    }
    /// What is wrong with a Life Aspiration that has no active Goal.
    public func missingGoal(of aspiration: RecordID<LifeAspiration>, today: Day) -> String {
        nextGoal(of: aspiration).map { "\($0.state(today: today)): \($0.title)" } ?? "No active Goal"
    }
}
