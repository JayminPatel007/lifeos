/// The weekly review's checklist, in order.
public enum ReviewStep: Int, CaseIterable, Sendable {
    case pillars, aspirationsWithoutGoal, stalledProjects, priorities, planNextWeek
    public var title: String {
        switch self {
        case .pillars: "Reflect on your Pillars"
        case .aspirationsWithoutGoal: "Check aspirations with no active Goal"
        case .stalledProjects: "Check Projects with no next Action"
        case .priorities: "Review this DuoCycle's priorities"
        case .planNextWeek: "Plan next week"
        }
    }

    /// For where there is no room for the title.
    public var shortTitle: String {
        switch self {
        case .pillars: "Pillars"
        case .aspirationsWithoutGoal: "Aspirations"
        case .stalledProjects: "Projects"
        case .priorities: "Priorities"
        case .planNextWeek: "Next week"
        }
    }

    /// What two of the steps look for, and what they found. `nil` when there is none.
    public func finding(in life: LifeData) -> (scope: Gap.Scope, count: Int, text: String)? {
        let scope: Gap.Scope, one: String, many: String
        switch self {
        case .aspirationsWithoutGoal:
            (scope, one, many) = (.aspirationsWithoutGoal, "aspiration without an active Goal", "aspirations without an active Goal")
        case .stalledProjects:
            (scope, one, many) = (.stalledProjects, "Project with no next Action", "Projects with no next Action")
        default: return nil
        }
        let count = life.gaps(scope).count
        return count == 0 ? nil : (scope, count, "\(count) \(count == 1 ? one : many)")
    }
}

public struct WeeklyReview: Equatable, Sendable {
    public let week: Day
    public private(set) var done: Set<ReviewStep>
    public private(set) var notes: String
    public private(set) var isComplete: Bool
    public let version: Int64
    public init(
        week: Day, done: Set<ReviewStep> = [], notes: String = "", isComplete: Bool = false, version: Int64 = 0
    ) {
        (self.week, self.done, self.notes, self.isComplete, self.version) = (week, done, notes, isComplete, version)
    }
    /// The week whose review goes with the week from `monday`. A week that has not
    /// begun has nothing to look back on, and planning it is a step of this week's review.
    public static func week(with monday: Day, today: Day) -> Day { min(monday, today.monday) }

    /// A complete review is read-only until it is reopened.
    public mutating func toggle(_ step: ReviewStep) {
        guard !isComplete else { return }
        done.formSymmetricDifference([step])
    }
    public mutating func write(_ text: String) { if !isComplete { notes = text } }
    public mutating func complete() { isComplete = true }
    public mutating func reopen() { isComplete = false }
}

/// One week: the shared data, the review, and what each day recorded.
public struct WeekSnapshot: Equatable, Sendable {
    public struct DayRecord: Equatable, Sendable {
        public let success: [RecordID<Action>]
        public let successDone: Int
        public let reflection: String
        public let values: [RecordID<Tracker>: TrackedValue]
        public init(
            success: [RecordID<Action>] = [], successDone: Int = 0, reflection: String = "",
            values: [RecordID<Tracker>: TrackedValue] = [:]
        ) {
            (self.success, self.successDone, self.reflection, self.values) = (success, successDone, reflection, values)
        }
    }
    public let life: LifeData
    public let monday: Day
    public private(set) var review: WeeklyReview
    /// Monday to Sunday.
    public let days: [DayRecord]
    public let trackers: [TrackerSummary]
    public init(life: LifeData, monday: Day, review: WeeklyReview, days: [DayRecord], trackers: [TrackerSummary]) {
        precondition(days.count == 7, "a week has seven days")
        (self.life, self.monday, self.review, self.days, self.trackers) = (life, monday, review, days, trackers)
    }
    /// Takes what the server stored in a save, before everything is read again.
    public mutating func didStore(_ review: WeeklyReview) {
        if review.week == monday, review.version >= self.review.version { self.review = review }
    }
    /// The days with something written.
    public var reflections: [(day: Day, text: String)] {
        zip(monday.week, days).filter { !$1.reflection.isEmpty }.map { ($0, $1.reflection) }
    }
}

/// The Week screen: is every Goal moving?
public struct WeekPlan: Equatable, Sendable {
    public struct Cell: Equatable, Sendable {
        /// Squares: done Actions, and on a past day the ones not done.
        public let done: [Action]
        public let missed: [Action]
        /// On today, the overdue ones. They share one chip.
        public let overdue: [Action]
        /// Chips, in order: success, then the rest.
        public let chips: [Action]
        var isEmpty: Bool { done.isEmpty && missed.isEmpty && overdue.isEmpty && chips.isEmpty }
    }
    public struct Row: Equatable, Sendable {
        public enum Kind: Equatable, Sendable {
            case goal(Goal, LifeAspiration, Hue)
            case noGoal(LifeAspiration, Hue)
            case upkeep
        }
        public let kind: Kind
        /// Monday to Sunday.
        public let cells: [Cell]
        /// Empty when there is only nothing to count.
        public let status: String
        public let needsAttention: Bool
        /// The last day with an Action. The Goal's line is solid up to it.
        public let lastDay: Int?
    }
    public let rows: [Row]
    /// No Action was done or is planned on any day.
    public var isBare: Bool { rows.allSatisfy { $0.cells.allSatisfy(\.isEmpty) } }

    public init(_ s: WeekSnapshot) {
        let life = s.life, today = life.today, days = s.monday.week
        func row(_ kind: Row.Kind, _ includes: (Action) -> Bool) -> Row {
            let cells = days.enumerated().map { index, day -> Cell in
                let done = life.done(on: day).filter(includes), open = life.open(on: day).filter(includes)
                if day < today { return Cell(done: done, missed: LifeData.inOrder(open.filter { !$0.isWaiting(on: day) }), overdue: [], chips: []) }
                let starred = s.days[index].success
                let ordered = LifeData.inOrder(open)
                return Cell(
                    done: done, missed: [],
                    overdue: day == today ? LifeData.inOrder(life.overdue.filter(includes)) : [],
                    chips: ordered.filter { starred.contains($0.id) }
                        + ordered.filter { !starred.contains($0.id) })
            }
            let done = cells.reduce(0) { $0 + $1.done.count }
            let planned = cells.reduce(0) { $0 + $1.chips.count }
            let isOver = days[6] < today, isAhead = days[0] > today
            let isBare = kind != .upkeep && !isOver && planned == 0 && cells.allSatisfy(\.overdue.isEmpty)
            let status =
                if done > 0 { "\(done) done\(isBare ? ", nothing planned" : "")" } else if planned > 0 {
                    "\(planned) planned"
                } else { isBare || isAhead ? "Nothing planned" : "" }
            return Row(
                kind: kind, cells: cells, status: status, needsAttention: isBare, lastDay: cells.lastIndex { !$0.isEmpty })
        }
        var rows: [Row] = []
        for aspiration in life.alignment.aspirations where aspiration.isActive {
            guard let hue = life.alignment.hue(of: aspiration.id) else { continue }
            let goals = life.alignment.goals.filter { $0.aspiration == aspiration.id && $0.isActive }
            rows += goals.map { goal in row(.goal(goal, aspiration, hue)) { life.serves($0, goal) } }
            if goals.isEmpty { rows.append(row(.noGoal(aspiration, hue)) { _ in false }) }
        }
        rows.append(row(.upkeep) { life.alignment.goal(servedBy: $0) == nil })
        self.rows = rows
    }
}
