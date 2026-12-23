/// One day: the shared data, and what was written on it.
public struct DaySnapshot: Equatable, Sendable {
    public let life: LifeData
    public let day: Day
    public let entry: DailyEntry
    public let values: [RecordID<Tracker>: TrackedValue]
    /// The values of the four weeks before.
    public let earlier: [RecordID<Tracker>: [TrackedValue]]
    public static let earlierDays = 28
    public init(
        life: LifeData, day: Day, entry: DailyEntry, values: [RecordID<Tracker>: TrackedValue] = [:],
        earlier: [RecordID<Tracker>: [TrackedValue]] = [:]
    ) {
        (self.life, self.day, self.entry, self.values, self.earlier) = (life, day, entry, values, earlier)
    }
    public var today: Day { life.today }
    public var alignment: Alignment { life.alignment }
}

/// The Day screen: what to do, in order, and what each Goal gets from it.
public struct DayPlan: Equatable, Sendable {
    public struct Section: Equatable, Sendable {
        public enum Kind: Hashable, Sendable {
            case success(isToday: Bool), backlog, today, completed, planned, notDone, dropped
        }
        public let kind: Kind
        public let actions: [Action]

        public var title: String {
            switch kind {
            case .success(let isToday): isToday ? "Today a success if" : "A success if"
            case .backlog: "Backlog"
            case .today: "Today"
            case .completed: "Completed"
            case .planned: "Planned"
            case .notDone: "Not done"
            case .dropped: "Dropped"
            }
        }
        public var count: String {
            if case .success = kind { "\(actions.count(where: \.isDone)) of \(actions.count) done" } else { "\(actions.count)" }
        }
    }

    /// One day of a Goal card's week.
    public enum Square: Equatable, Sendable { case empty, planned, done(Int) }

    public struct GoalCard: Identifiable, Equatable, Sendable {
        public var id: RecordID<Goal> { goal.id }
        public let goal: Goal
        public let aspiration: LifeAspiration
        public let hue: Hue
        /// No Action serves the Goal on this day.
        public let isDry: Bool
        public let status: String
        public let daysToTarget: Int
        public let squares: [Square]
    }

    /// In the order of the screen. None is empty.
    public let sections: [Section]
    public let cards: [GoalCard]
    /// Active Life Aspirations with no active Goal.
    public let withoutGoal: [LifeAspiration]

    /// Every row, dropped ones included.
    public var actions: [Action] { sections.flatMap(\.actions) }
    /// The day's Actions, without the ones dropped on it. What the screen counts.
    public var counted: [Action] { Self.counted(sections) }
    private static func counted(_ sections: [Section]) -> [Action] {
        sections.filter { $0.kind != .dropped }.flatMap(\.actions)
    }

    /// What is selected after a change. When the selected Action has left the list,
    /// or was dropped, it is the one that took its place, so that going down the list goes on.
    public func selection(_ id: RecordID<Action>?, before: DayPlan) -> RecordID<Action>? {
        guard let id else { return nil }
        let wasCounted = before.counted.contains { $0.id == id }
        let rows = wasCounted ? counted : actions
        if rows.contains(where: { $0.id == id }) { return id }
        guard let index = (wasCounted ? before.counted : before.actions).firstIndex(where: { $0.id == id }), !rows.isEmpty
        else { return nil }
        return rows[min(index, rows.count - 1)].id
    }

    public init(_ s: DaySnapshot) {
        let sections = Self.sections(s)
        let shown = Self.counted(sections)
        self.sections = sections

        let active = s.alignment.goals.filter(\.isActive)
        let cards = active.compactMap { goal -> (card: GoalCard, open: Int, all: Int)? in
            guard let aspiration = s.alignment.aspiration(of: goal), aspiration.isActive,
                let hue = s.alignment.hue(of: aspiration.id)
            else { return nil }
            let serves = { (a: Action) in s.life.serves(a, goal) }
            let mine = shown.filter(serves)
            let open = mine.count { !$0.isDone }
            let squares = s.day.week.map { day -> Square in
                let done = s.life.done(on: day).count(where: serves)
                if done > 0 { return .done(done) }
                return s.life.open(on: day).contains(where: serves) ? .planned : .empty
            }
            let card = GoalCard(
                goal: goal, aspiration: aspiration, hue: hue, isDry: mine.isEmpty,
                status: Self.status(s, open: open, done: mine.count - open, squares: squares),
                daysToTarget: s.today.days(until: goal.target), squares: squares)
            return (card, open, mine.count)
        }
        self.cards = cards.sorted {
            ($1.open, $1.all, $0.card.goal.target) < ($0.open, $0.all, $1.card.goal.target)
        }.map(\.card)
        withoutGoal = s.alignment.aspirations.filter { aspiration in
            aspiration.isActive && !active.contains { $0.aspiration == aspiration.id }
        }
    }

    private static func sections(_ s: DaySnapshot) -> [Section] {
        let ordered = LifeData.inOrder
        let open = s.life.open(on: s.day), done = s.life.done(on: s.day)
        // A star stays with its day, also when the Action was done on a later one.
        let starred = s.life.actions.filter { s.entry.isStarred($0.id) }
        let success = Section(
            // What is left to do comes before what is done.
            kind: .success(isToday: s.day == s.today),
            actions: ordered(starred.filter { !$0.isDone }) + ordered(starred.filter(\.isDone)))
        let otherOpen = ordered(open.filter { !s.entry.isStarred($0.id) })
        let otherDone = ordered(done.filter { !s.entry.isStarred($0.id) })
        let dropped = Section(kind: .dropped, actions: ordered(s.life.dropped(on: s.day)))
        let all: [Section]
        if s.day == s.today {
            all = [
                success,
                Section(kind: .backlog, actions: ordered(s.life.overdue)),
                Section(kind: .today, actions: otherOpen),
                Section(kind: .completed, actions: otherDone),
                dropped,
            ]
        } else if s.day > s.today {
            all = [Section(kind: .planned, actions: ordered(open))]
        } else {
            all = [
                success,
                Section(kind: .completed, actions: otherDone),
                Section(kind: .notDone, actions: otherOpen),
                dropped,
            ]
        }
        return all.filter { !$0.actions.isEmpty }
    }

    private static func status(_ s: DaySnapshot, open: Int, done: Int, squares: [Square]) -> String {
        if open + done == 0 {
            guard s.day == s.today else { return "Nothing this day" }
            let last = squares.prefix(s.today.weekday).lastIndex {
                if case .done = $0 { true } else { false }
            }
            return last.map { "Nothing today, last moved \(s.today.week[$0].weekdayShort)" } ?? "Nothing today"
        }
        if s.day > s.today { return "\(open) planned" }
        if s.day < s.today { return "\(done) done" }
        return "\(open) open\(done > 0 ? ", \(done) done" : "") today"
    }
}
