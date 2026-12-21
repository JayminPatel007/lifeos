/// Everything the server knows about one day and the week around it.
public struct DaySnapshot: Equatable, Sendable {
    /// One day's Actions: those done on it, and the open ones due on it.
    public struct Load: Equatable, Sendable {
        public let done: [Action]
        public let planned: [Action]
        public var actions: [Action] { done + planned }
        public init(done: [Action], planned: [Action]) { (self.done, self.planned) = (done, planned) }
    }

    public let day: Day
    public let today: Day
    public let alignment: Alignment
    /// Open Actions with a Do Date before today.
    public let overdue: [Action]
    /// Monday to Sunday of the week that holds `day`.
    public let week: [Load]
    public let entry: DailyEntry
    public let duoCycle: DuoCycle?
    public let trackers: [Tracker]
    public let values: [RecordID<Tracker>: TrackedValue]

    public init(
        day: Day, today: Day, alignment: Alignment, overdue: [Action], week: [Load],
        entry: DailyEntry, duoCycle: DuoCycle?, trackers: [Tracker],
        values: [RecordID<Tracker>: TrackedValue]
    ) {
        precondition(week.count == 7, "a week has seven days")
        (self.day, self.today, self.alignment, self.overdue, self.week) =
            (day, today, alignment, overdue, week)
        (self.entry, self.duoCycle, self.trackers, self.values) = (entry, duoCycle, trackers, values)
    }
}

/// The Day screen: what to do, in order, and what each Goal gets from it.
public struct DayPlan: Equatable, Sendable {
    public struct Section: Equatable, Sendable {
        public enum Kind: Equatable, Sendable {
            case success, backlog, today, completed, planned, notDone
        }
        public let kind: Kind
        public let actions: [Action]

        public var title: String {
            switch kind {
            case .success: "Today a success if"
            case .backlog: "Backlog"
            case .today: "Today"
            case .completed: "Completed"
            case .planned: "Planned"
            case .notDone: "Not done"
            }
        }
        public var count: String {
            kind == .success
                ? "\(actions.count(where: \.isDone)) of \(actions.count) done" : "\(actions.count)"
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

    public var actions: [Action] { sections.flatMap(\.actions) }

    public init(_ s: DaySnapshot) {
        let load = s.week[s.day.weekday]
        let sections = Self.sections(s, load)
        let shown = sections.flatMap(\.actions)
        self.sections = sections

        let active = s.alignment.goals.filter(\.isActive)
        let cards = active.compactMap { goal -> (card: GoalCard, open: Int, all: Int)? in
            guard let aspiration = s.alignment.aspiration(of: goal), aspiration.isActive,
                let hue = s.alignment.hue(of: aspiration.id)
            else { return nil }
            let serves = { (a: Action) in s.alignment.goal(servedBy: a)?.id == goal.id }
            let mine = shown.filter(serves)
            let open = mine.count { !$0.isDone }
            let squares = s.week.map { load -> Square in
                let done = load.done.count(where: serves)
                if done > 0 { return .done(done) }
                return load.planned.contains(where: serves) ? .planned : .empty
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

    private static func sections(_ s: DaySnapshot, _ load: DaySnapshot.Load) -> [Section] {
        let ordered = { (actions: [Action]) in
            actions.sorted {
                ($0.priority, $0.doDate, $0.title.text) < ($1.priority, $1.doDate, $1.title.text)
            }
        }
        let all: [Section]
        if s.day == s.today {
            let ofToday = load.planned + load.done
            let starred = ofToday.filter { s.entry.isStarred($0.id) }
            all = [
                // What is left to do comes before what is done.
                Section(
                    kind: .success,
                    actions: ordered(starred.filter { !$0.isDone }) + ordered(starred.filter(\.isDone))),
                Section(kind: .backlog, actions: ordered(s.overdue)),
                Section(kind: .today, actions: ordered(load.planned.filter { !s.entry.isStarred($0.id) })),
                Section(kind: .completed, actions: ordered(load.done.filter { !s.entry.isStarred($0.id) })),
            ]
        } else if s.day > s.today {
            all = [Section(kind: .planned, actions: ordered(load.planned))]
        } else {
            all = [
                Section(kind: .completed, actions: ordered(load.done)),
                Section(kind: .notDone, actions: ordered(load.planned)),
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
