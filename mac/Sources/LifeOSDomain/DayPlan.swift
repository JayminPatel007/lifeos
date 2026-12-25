/// One day: the shared data, and what was written on it.
public struct DaySnapshot: Equatable, Sendable {
    public let life: LifeData
    public let day: Day
    public private(set) var entry: DailyEntry
    public let values: [RecordID<Tracker>: TrackedValue]
    /// The values of the four weeks before.
    public let earlier: [RecordID<Tracker>: [TrackedValue]]
    public static let earlierDays = 28
    /// The Trackers over the four weeks up to the day, or up to today for a coming day.
    public let recentTrackers: RecentTrackers?
    public init(
        life: LifeData, day: Day, entry: DailyEntry, values: [RecordID<Tracker>: TrackedValue] = [:],
        earlier: [RecordID<Tracker>: [TrackedValue]] = [:], recentTrackers: RecentTrackers? = nil
    ) {
        (self.life, self.day, self.entry, self.values, self.earlier) = (life, day, entry, values, earlier)
        self.recentTrackers = recentTrackers ?? (day < life.today ? nil : life.recentTrackers)
    }
    public var today: Day { life.today }
    public var alignment: Alignment { life.alignment }
    /// Takes what the server stored in a save, before everything is read again.
    public mutating func didStore(_ entry: DailyEntry) {
        if entry.date == day, entry.version >= self.entry.version { self.entry = entry }
    }
}

/// The star that an Action has in the list of one day.
public enum RowStar: Equatable, Sendable {
    /// It can be given and taken back.
    case free(isOn: Bool)
    /// An open Action of an earlier day, in the list of today. A star brings it to today.
    case comesToday(wasSuccess: Bool)
    /// Today lists it, as done or waiting, and it is planned for another day. Only that day can star it.
    case ofAnotherDay
    /// A past day keeps the star of a success Action, to be read only.
    case was
}
extension DaySnapshot {
    /// `nil` for one that has no star here and needs none: a dropped one, one that a Routine will bring, and
    /// one that a past day has without a star.
    public func star(of action: Action) -> RowStar? {
        let isOn = entry.isStarred(action.id)
        if day < today { return isOn ? .was : nil }
        if action.isExpected { return nil }
        if action.isOn(day) { return .free(isOn: isOn) }
        if action.isDropped { return nil }
        guard action.isOpen, action.doDate < today else { return .ofAnotherDay }
        return .comesToday(wasSuccess: life.success.contains(action.id))
    }
}

/// The Day screen: what to do, in order, and what each Goal gets from it.
public struct DayPlan: Equatable, Sendable {
    public struct Section: Equatable, Sendable {
        public enum When: Sendable { case past, today, coming }
        public enum Kind: Hashable, Sendable {
            case success(When), backlog, today, waiting, completed, planned, notDone, dropped
        }
        public let kind: Kind
        public let actions: [Action]
        /// How many of them were done by the end of the day.
        public let done: Int

        /// What is counted, and serves a Goal on this day. Neither what waits nor what was dropped does.
        public var isCounted: Bool { kind != .waiting && kind != .dropped }

        public var title: String {
            switch kind {
            case .success(let when): when == .today ? "Today a success if" : "A success if"
            case .backlog: "Backlog"
            case .today: "Today"
            case .waiting: "Waiting"
            case .completed: "Completed"
            case .planned: "Planned"
            case .notDone: "Not done"
            case .dropped: "Dropped"
            }
        }
        public var count: String {
            switch kind {
            // Before its day, most often nothing is done yet.
            case .success(.coming) where done == 0: "\(actions.count)"
            case .success: "\(done) of \(actions.count) done"
            default: "\(actions.count)"
            }
        }
    }

    /// One day of a Goal card's week.
    public enum Square: Equatable, Sendable { case empty, planned, done(Int) }

    public struct GoalCard: Identifiable, Equatable, Sendable {
        public var id: RecordID<Goal> { goal.id }
        public let goal: Goal
        public let aspiration: LifeAspiration
        public let hue: Hue
        /// No Action serves the Goal on this day, and none is planned for a later one of its week.
        public let isDry: Bool
        public let status: String
        /// From the open day. Negative when the target is over.
        public let daysToTarget: Int
        /// Its Project that is due soon or late, from the open day. `nil` on a past day.
        public let due: ProjectDue?
        /// What the Goal's Tracker says, or `nil`.
        public let measure: String?
        /// Monday to Sunday.
        public let squares: [Square]
        /// The squares in words, such as "Mon 2 done, Fri planned".
        public var weekText: String {
            let days = zip(Weekdays.names, squares).compactMap { name, square -> String? in
                switch square {
                case .empty: nil
                case .planned: "\(name.prefix(3)) planned"
                case .done(let count): "\(name.prefix(3)) \(count) done"
                }
            }
            return days.isEmpty ? "Nothing this week" : days.joined(separator: ", ")
        }

        public var isLate: Bool { daysToTarget < 0 }
        /// What follows the number of days.
        public var daysText: String { (abs(daysToTarget) == 1 ? "day " : "days ") + (isLate ? "late" : "to target") }
    }

    /// In the order of the screen. None is empty.
    public let sections: [Section]
    public let cards: [GoalCard]
    /// Active Life Aspirations with no active Goal.
    public let withoutGoal: [LifeAspiration]

    /// Every row, dropped ones included.
    public var actions: [Action] { sections.flatMap(\.actions) }
    /// The day's Actions, without what waits and what was dropped on it. What the screen counts.
    public var counted: [Action] { Self.counted(sections) }
    private static func counted(_ sections: [Section]) -> [Action] {
        sections.filter(\.isCounted).flatMap(\.actions)
    }

    /// What is selected after a change. Of several, the ones that are still in the list.
    public func remaining(_ selected: ActionSelection?, before: DayPlan) -> ActionSelection? {
        guard let selected else { return nil }
        if selected.isSeveral, let left = selected.among(actions.map(\.id)) { return left }
        return selection(selected.lead, before: before).map(ActionSelection.init)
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
            let open = mine.count { !$0.isDone(by: s.day) }
            let squares = s.day.week.map { day -> Square in
                let done = s.life.done(on: day).count(where: serves)
                if done > 0 { return .done(done) }
                return s.life.open(on: day).contains(where: serves) ? .planned : .empty
            }
            // A past day is a record, and has nothing to come.
            let next = s.day < s.today ? nil : zip(s.day.week, squares).first { $0 > s.day && $1 == .planned }?.0
            let card = GoalCard(
                goal: goal, aspiration: aspiration, hue: hue, isDry: mine.isEmpty && next == nil,
                status: Self.status(s, goal, mine, next: next), daysToTarget: s.day.days(until: goal.target),
                due: s.day < s.life.today ? nil : ProjectDue(goal, s.life, on: s.day),
                measure: s.life.measure(of: goal, in: s.recentTrackers), squares: squares)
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
        let ordered = LifeData.inOrder, successOrdered = LifeData.inSuccessOrder
        let open = s.life.open(on: s.day), done = s.life.done(on: s.day)
        let isDone = { (a: Action) in a.isDone(by: s.day) }
        func section(_ kind: Section.Kind, _ actions: [Action]) -> Section {
            Section(kind: kind, actions: actions, done: actions.count(where: isDone))
        }
        let starred = s.life.actions.filter { s.entry.isStarred($0.id) }
        // What is left to do comes before what is done.
        let success = section(
            .success(s.day == s.today ? .today : s.day < s.today ? .past : .coming),
            successOrdered(starred.filter { !isDone($0) }) + successOrdered(starred.filter(isDone)))
        let others = open.filter { !s.entry.isStarred($0.id) }
        // Today has every one, whatever its Do Date. Another day has its own, and a past one those that waited by then.
        let waits = { (a: Action) in s.day < s.today ? a.isWaiting(on: s.day) : a.isWaiting }
        let waiting = section(
            .waiting, (s.day == s.today ? s.life.waiting : ordered(others.filter(waits))).filter { !s.entry.isStarred($0.id) })
        let otherOpen = ordered(others.filter { !waits($0) })
        let otherDone = ordered(done.filter { !s.entry.isStarred($0.id) })
        let dropped = section(.dropped, ordered(s.life.dropped(on: s.day)))
        let all: [Section]
        if s.day == s.today {
            let wasStarred = { (a: Action) in s.life.success.contains(a.id) }
            let overdue = ordered(s.life.overdue)
            all = [
                success,
                section(.today, otherOpen),
                // What mattered most on its day comes first.
                section(.backlog, overdue.filter(wasStarred) + overdue.filter { !wasStarred($0) }),
                waiting,
                section(.completed, otherDone),
                dropped,
            ]
        } else if s.day > s.today {
            all = [success, section(.planned, otherOpen), waiting]
        } else {
            all = [
                success,
                section(.completed, otherDone),
                section(.notDone, otherOpen),
                waiting,
                dropped,
            ]
        }
        return all.filter { !$0.actions.isEmpty }
    }

    /// `mine` are the Actions of the day that serve `goal`, and `next` is the first later day of the week with one.
    private static func status(_ s: DaySnapshot, _ goal: Goal, _ mine: [Action], next: Day?) -> String {
        let waiting = s.day == s.today ? s.life.waiting.count { a in s.life.serves(a, goal) && !mine.contains { $0.id == a.id } } : 0
        if mine.isEmpty {
            if let next { return "Nothing \(s.day == s.today ? "today" : "this day"), next on \(next.weekdayShort)" }
            if waiting > 0 { return "Nothing today, \(waiting) waiting" }
            guard s.day == s.today else { return "Nothing this day" }
            guard let last = s.life.lastDone(for: goal)?.completedOn else { return "Nothing today" }
            return last < s.today.monday
                ? "Nothing done since \(last.short(today: s.today))" : "Nothing today, last done \(last.weekdayShort)"
        }
        if s.day > s.today { return "\(mine.count) planned" }
        let done = mine.count { $0.isDone(by: s.day) }
        if s.day < s.today { return done == 0 ? "Nothing done" : "\(done) done" }
        if done == mine.count, waiting == 0 { return "\(done) done today" }
        let overdue = mine.count { $0.isOverdue(on: s.today) }
        return [(mine.count - done - overdue, "today"), (overdue, "overdue"), (done, "done"), (waiting, "waiting")]
            .filter { $0.0 > 0 }.map { "\($0) \($1)" }.joined(separator: ", ")
    }
}

/// The active Project of a Goal with the nearest target, once that is a week away or has passed.
public struct ProjectDue: Equatable, Sendable {
    public static let days = 7
    /// "File the tax return, 2 days left", ending in "and 1 more" when others are due too.
    public let text: String
    public let isLate: Bool

    init?(_ goal: Goal, _ life: LifeData, on day: Day) {
        let due = life.alignment.projects.filter { $0.goal == goal.id && $0.isActive && day.days(until: $0.target) <= Self.days }
            .sorted { $0.target < $1.target }
        guard let first = due.first else { return nil }
        let left = day.days(until: first.target), days = abs(left) == 1 ? "1 day" : "\(abs(left)) days"
        let when = left == 0 ? day == life.today ? "due today" : "due this day" : "\(days) \(left < 0 ? "late" : "left")"
        text = "\(first.title), \(when)\(due.count > 1 ? ", and \(due.count - 1) more" : "")"
        isLate = left < 0
    }
}
