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

    /// What a step is about, and where that is.
    public struct Finding: Equatable, Sendable {
        public enum Place: Equatable, Sendable {
            case gaps(Gap.Scope)
            /// The week from this Monday, to plan it.
            case week(Day)
        }
        public let place: Place
        /// How many there are to fix. A week with nothing left to plan has 0, and still opens.
        public let count: Int
        /// "1 Project with no next Action"
        public let text: String
    }
    /// What `review` has under this step. `nil` when there is nothing to lead to.
    public func finding(in life: LifeData, for review: WeeklyReview) -> Finding? {
        let scope: Gap.Scope, text: String
        func counted(_ count: Int, _ one: String, _ many: String) -> String? { count == 0 ? nil : "\(count) \(count == 1 ? one : many)" }
        switch self {
        case .aspirationsWithoutGoal:
            scope = .aspirationsWithoutGoal
            text = counted(life.gaps(scope).count, "aspiration without an active Goal", "aspirations without an active Goal") ?? ""
        case .stalledProjects:
            scope = .standingStill
            let projects = life.gaps(scope).count { if case .stalledProject = $0 { true } else { false } }
            text = [
                counted(projects, "Project with no next Action", "Projects with no next Action"),
                counted(life.gaps(scope).count - projects, "Routine that is not done", "Routines that are not done"),
            ].compactMap { $0 }.joined(separator: ", ")
        case .planNextWeek:
            let next = review.week.adding(7)
            guard next.adding(6) >= life.today else { return nil }
            let count = life.unplannedGoals(in: next).count
            return Finding(
                place: .week(next), count: count,
                text: count == 0
                    ? "Open \(Day.week(next, today: life.today))" : "\(count) Goal\(count == 1 ? "" : "s") with nothing planned")
        case .pillars, .priorities: return nil
        }
        let count = life.gaps(scope).count
        return count == 0 || !review.asksForFixes(today: life.today) ? nil : Finding(place: .gaps(scope), count: count, text: text)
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

    /// Whether what is missing now belongs to this review. It does until the week is over, and in
    /// the week after it while the review is open, because that is when a late review plans.
    public func asksForFixes(today: Day) -> Bool {
        today < week.adding(7) || !isComplete && today < week.adding(14)
    }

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

    /// What there is to read in the review: "Notes, 1 reflection". Empty with neither.
    public var written: String {
        let days = reflections.count
        return [review.notes.isEmpty ? "" : "Notes", days == 0 ? "" : "\(days) reflection\(days == 1 ? "" : "s")"]
            .filter { !$0.isEmpty }.joined(separator: ", ")
    }

    /// What was done in the week for one Goal, or for none.
    public struct DoneWork: Equatable, Sendable {
        public struct Line: Equatable, Sendable {
            public let title: String
            /// Each once, in order. What a Routine brings is one line, and not one for each day.
            public let days: [Day]
            /// "Mon, Wed", or "5 days" where the names would crowd out the title.
            public var when: String {
                days.count > 3 ? "\(days.count) days" : days.map(\.weekdayShort).joined(separator: ", ")
            }
        }
        /// `nil` for Upkeep.
        public let goal: Goal?
        /// By the day each was first done.
        public let lines: [Line]
    }
    /// By Goal, in the order that every screen but Day lists them, and Upkeep last.
    public var doneWork: [DoneWork] {
        let done = monday.week.flatMap { life.done(on: $0) }
        func work(_ goal: Goal?) -> DoneWork? {
            let own = done.filter { life.alignment.goal(servedBy: $0)?.id == goal?.id }
            var titles: [String] = [], days: [String: [Day]] = [:]
            for action in own {
                let title = action.title.text, day = action.completedOn!
                if days[title] == nil { titles.append(title) }
                if days[title]?.last != day { days[title, default: []].append(day) }
            }
            return own.isEmpty ? nil : DoneWork(goal: goal, lines: titles.map { .init(title: $0, days: days[$0]!) })
        }
        let goals = life.alignment.aspirations.flatMap { aspiration in
            life.alignment.goals.filter { $0.aspiration == aspiration.id }
        }
        return (goals + [nil]).compactMap(work)
    }
    /// How many Actions were done in the week.
    public var doneCount: Int { life.actions.count { $0.completedOn.map(monday.week.contains) == true } }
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
        /// Whether more can come after that day. A Goal that is completed or dropped has ended.
        public var goesOn: Bool { if case .goal(let goal, _, _) = kind { goal.isAhead } else { true } }
    }
    public let rows: [Row]
    /// No Action was done or is planned on any day.
    public var isBare: Bool { rows.allSatisfy { $0.cells.allSatisfy(\.isEmpty) } }

    public init(_ s: WeekSnapshot) {
        let life = s.life, today = life.today, days = s.monday.week
        /// `state` says why a Goal is not under way. Such a Goal needs no plan.
        func row(_ kind: Row.Kind, state: String? = nil, needsPlan: Bool = true, _ includes: (Action) -> Bool) -> Row {
            let cells = days.enumerated().map { index, day -> Cell in
                let done = life.done(on: day).filter(includes), open = life.open(on: day).filter(includes)
                if day < today { return Cell(done: done, missed: LifeData.inOrder(open.filter { !$0.isWaiting(on: day) }), overdue: [], chips: []) }
                let starred = s.days[index].success
                let ordered = LifeData.inOrder(open)
                return Cell(
                    done: done, missed: [],
                    overdue: day == today ? LifeData.inOrder(life.overdue.filter(includes)) : [],
                    chips: LifeData.inSuccessOrder(open.filter { starred.contains($0.id) })
                        + ordered.filter { !starred.contains($0.id) })
            }
            let done = cells.reduce(0) { $0 + $1.done.count }
            let planned = cells.reduce(0) { $0 + $1.chips.count }
            let isOver = days[6] < today, isAhead = days[0] > today
            let isBare = needsPlan && !isOver && planned == 0 && cells.allSatisfy(\.overdue.isEmpty)
            let count =
                if done > 0 { "\(done) done\(isBare ? ", nothing planned" : "")" } else if planned > 0 {
                    "\(planned) planned"
                } else { state == nil && (isBare || isAhead) ? "Nothing planned" : "" }
            return Row(
                kind: kind, cells: cells, status: [state ?? "", count].filter { !$0.isEmpty }.joined(separator: ", "), needsAttention: isBare, lastDay: cells.lastIndex { !$0.isEmpty })
        }
        var rows: [Row] = []
        for aspiration in life.alignment.aspirations {
            guard let hue = life.alignment.hue(of: aspiration.id) else { continue }
            let goals = life.alignment.goals.filter { $0.aspiration == aspiration.id }
            for goal in goals {
                let isUnderWay = goal.isActive && aspiration.isActive
                let row = row(
                    .goal(goal, aspiration, hue), state: goal.isActive ? nil : goal.state(today: today), needsPlan: isUnderWay
                ) { life.serves($0, goal) }
                // What was done for another one, or is still open, belongs to the week all the same.
                if isUnderWay || !row.cells.allSatisfy(\.isEmpty) { rows.append(row) }
            }
            if aspiration.isActive, !goals.contains(where: \.isActive) {
                rows.append(row(.noGoal(aspiration, hue)) { _ in false })
            }
        }
        rows.append(row(.upkeep, needsPlan: false) { life.alignment.goal(servedBy: $0) == nil })
        self.rows = rows
    }
}
