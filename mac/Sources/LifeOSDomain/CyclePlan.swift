/// The DuoCycle screen: will the priorities land in the time left?
public struct CyclePlan: Equatable, Sendable {
    public struct Lane: Equatable, Sendable {
        public let goal: Goal
        public let hue: Hue?
        public struct Week: Equatable, Sendable {
            /// 0 to 7
            public let index: Int
            public let done: Int
        }
        /// Up to this week. The ones that began before the Goal was created
        /// are left out, unless something was done for it.
        public let weeks: [Week]
        /// Where the line begins: the day the Goal was created or starts, or its first week above.
        public let start: Day
        /// Open Actions from today to the end of the DuoCycle, by day.
        public let planned: [Action]
        /// All that is left to do for the Goal, also after the DuoCycle.
        public let work: OpenWork
        /// Projects that are due inside the DuoCycle and not completed.
        public let targets: [Project]
        /// "Nothing planned after 5 Feb", "Nothing from 5 Feb to 9 Mar", or `nil` when a Routine keeps coming.
        /// "Not started" or "Starts 1 Mar" for such a Goal, whatever is planned, because that comes first.
        /// `nil` also under an inactive Life Aspiration, which asks for nothing.
        public let warning: String?
        /// How close the Goal is to its number, such as "8 of 20".
        public let progress: String?
    }
    public struct PriorityRow: Equatable, Sendable {
        public let index: Int
        public let priority: DuoCycle.Priority
        public let lane: Lane?
    }
    public let priorities: [PriorityRow]
    /// Active Goals that no priority names.
    public let others: [Lane]
    public var achieved: Int { priorities.count { $0.priority.isAchieved } }

    public init(_ life: LifeData, _ cycle: DuoCycle) {
        let today = life.today, days = cycle.start...cycle.lastDay
        func lane(_ goal: Goal) -> Lane {
            let work = life.work(for: goal), planned = work.ahead.filter { days.contains($0.doDate) }
            let last = planned.last.map { $0.doDate == today ? "today" : $0.doDate.short }
            let later = work.ahead.first { $0.doDate > cycle.lastDay }?.doDate.short(today: today)
            let warning =
                switch (last, later) {
                case (let last?, let later?): "Nothing from \(last) to \(later)"
                case (let last?, nil): "Nothing planned after \(last)"
                case (nil, let later?): "Nothing before \(later)"
                case (nil, nil): "Nothing planned"
                }
            let mondays = cycle.weekStarts.filter { $0 <= today }
            let weeks = mondays.enumerated().map { index, monday in
                Lane.Week(index: index, done: life.done(for: goal, in: monday...monday.adding(6)))
            }
            let shown = weeks.filter { $0.done > 0 || mondays[$0.index] >= goal.begins }
            let firstDone = weeks.first { $0.done > 0 }.map { mondays[$0.index] }
            return Lane(
                goal: goal, hue: life.alignment.hue(of: goal), weeks: shown,
                start: max(cycle.start, min(goal.begins, firstDone ?? goal.begins)),
                planned: planned, work: work,
                targets: life.alignment.projects.filter {
                    $0.goal == goal.id && !$0.isOver && days.contains($0.target)
                },
                warning: life.alignment.aspiration(of: goal)?.isActive != true
                    ? nil : goal.status == .notStarted
                    ? goal.state(today: today) : work.ahead.contains(where: \.isExpected) ? nil : warning,
                progress: life.progress(of: goal, in: life.recentTrackers))
        }
        priorities = cycle.priorities.enumerated().map { index, priority in
            PriorityRow(index: index, priority: priority, lane: life.alignment.goal(priority.goal).map(lane))
        }
        let named = Set(cycle.priorities.compactMap(\.goal))
        others = life.alignment.activeGoals.filter { !named.contains($0.id) }.map(lane)
    }
}

/// The Year screen: where does each Life Aspiration land?
public struct YearPlan: Equatable, Sendable {
    public struct Mark: Identifiable, Equatable, Sendable {
        public enum Shape: Equatable, Sendable {
            /// From the later of today and 1 January to the target or year's end.
            case ribbon(from: Day, to: Day), outline(from: Day, to: Day)
            case check(Day), late(Day)
        }
        public var id: RecordID<Goal> { goal.id }
        public let goal: Goal
        public let shape: Shape
        public let label: String
    }
    public struct Row: Identifiable, Equatable, Sendable {
        public var id: RecordID<LifeAspiration> { aspiration.id }
        public let aspiration: LifeAspiration
        public let hue: Hue
        public let marks: [Mark]
        public let status: String
        public let needsAttention: Bool
    }
    public struct Slot: Equatable, Sendable {
        public enum Kind: Equatable, Sendable { case current, free, past(achieved: Int, of: Int), planned }
        public let start: Day
        public let kind: Kind
    }
    /// A day that the calendar sets: when an Action with the priority Scheduled happens, or a deadline.
    public struct FixedDate: Identifiable, Equatable, Sendable {
        public struct ID: Hashable, Sendable { let action: RecordID<Action>, isDeadline: Bool }
        public var id: ID { ID(action: action.id, isDeadline: isDeadline) }
        public let action: Action
        public let hue: Hue?
        public let day: Day
        public let isDeadline: Bool
        /// "12 Mar", or "due 12 Mar" for a deadline.
        public var when: String { "\(isDeadline ? "due " : "")\(day.short)" }
    }
    public let rows: [Row]
    /// The ones after today, by day. What a Routine brings has none, because it comes again.
    public let fixedDates: [FixedDate]
    public let slots: [Slot]
    public var freeSlots: Int { slots.count { $0.kind == .free } }

    public init(_ life: LifeData, year: Int) {
        let today = life.today
        let first = Day(year: year, month: 1, day: 1)!, last = Day(year: year, month: 12, day: 31)!
        rows = life.alignment.aspirations.filter(\.isActive).compactMap { aspiration in
            guard let hue = life.alignment.hue(of: aspiration.id) else { return nil }
            let goals = life.alignment.goals.filter { $0.aspiration == aspiration.id }
            let marks = goals.sorted { ($0.status, $0.target) < ($1.status, $1.target) }.compactMap { goal -> Mark? in
                let from = max(today, first, goal.isActive ? first : goal.startsOn ?? first), to = min(goal.target, last)
                switch goal.status {
                case .dropped: return nil
                case .completed:
                    guard goal.target.year == year else { return nil }
                    return Mark(goal: goal, shape: .check(goal.target), label: "Completed")
                case .active, .notStarted:
                    guard today <= last, goal.target >= first, goal.isActive || goal.startsOn ?? first <= last else { return nil }
                    if goal.target < today {
                        return Mark(goal: goal, shape: .late(today), label: late(goal.target, today))
                    }
                    let more = (life.duoCycle?.lastDay ?? today).days(until: goal.target) / (DuoCycle.weeks * 7)
                    let when =
                        life.duoCycle.map { goal.target <= $0.lastDay } == true
                        ? "during this DuoCycle"
                        : more > 0 ? "after \(more) more DuoCycle\(more == 1 ? "" : "s")" : "during the next DuoCycle"
                    let status = goal.isActive ? "" : ", \(goal.state(today: today))"
                    return Mark(
                        goal: goal, shape: goal.isActive ? .ribbon(from: from, to: to) : .outline(from: from, to: to),
                        label: "\(goal.target.short(today: today))\(status), \(when)")
                }
            }
            let active = goals.count(where: \.isActive), completed = marks.count { if case .check = $0.shape { true } else { false } }
            return Row(
                aspiration: aspiration, hue: hue, marks: marks,
                status: active == 0
                    ? life.alignment.missingGoal(of: aspiration.id, today: today) : "\(active) active\(completed > 0 ? ", \(completed) completed" : "")",
                needsAttention: active == 0)
        }
        fixedDates = life.actions.filter { action in
            if case .routine = action.link { false } else { action.isOpen }
        }.flatMap { action -> [FixedDate] in
            let hue = life.alignment.hue(of: life.alignment.goal(servedBy: action)), isScheduled = action.priority == .scheduled
            let happens = isScheduled ? FixedDate(action: action, hue: hue, day: action.doDate, isDeadline: false) : nil
            // One that happens on its deadline has one mark.
            let due = action.deadline.flatMap { day in
                isScheduled && day == action.doDate ? nil : FixedDate(action: action, hue: hue, day: day, isDeadline: true)
            }
            return [happens, due].compactMap { $0 }
        }
        .filter { $0.day > today && $0.day.year == year }
        .sorted { ($0.day, $0.action.title.text) < ($1.day, $1.action.title.text) }
        var slots = life.duoCycles.filter { $0.start.year == year }.map { cycle in
            Slot(
                start: cycle.start,
                kind: cycle.lastDay < today
                    ? .past(achieved: cycle.achieved, of: cycle.priorities.count)
                    : cycle.start > today ? .planned : .current)
        }
        // Every eight weeks that are still to come and that no DuoCycle has a day of, also between two of them.
        var next = max(first, today).adding(6).monday
        while next.adding(DuoCycle.weeks * 7 - 1) <= last {
            if let taken = life.duoCycles.first(where: { $0.overlaps(from: next) }) {
                next = taken.lastDay.adding(1)
            } else {
                slots.append(Slot(start: next, kind: .free))
                next = next.adding(DuoCycle.weeks * 7)
            }
        }
        self.slots = slots.sorted { $0.start < $1.start }
    }
}

/// "Due 12 Jan, 16 days late"
public func late(_ target: Day, _ today: Day) -> String {
    let days = target.days(until: today)
    return "Due \(target.short(today: today)), \(days) day\(days == 1 ? "" : "s") late"
}

public struct AnnualReview: Equatable, Sendable {
    public static let maxCharacters = 10_000
    public let year: Int
    public var highlights, lessons, nextFocus: String
    public private(set) var isComplete: Bool
    public let version: Int64
    public init(
        year: Int, highlights: String = "", lessons: String = "", nextFocus: String = "", isComplete: Bool = false,
        version: Int64 = 0
    ) {
        (self.year, self.highlights, self.lessons, self.nextFocus) = (year, highlights, lessons, nextFocus)
        (self.isComplete, self.version) = (isComplete, version)
    }
    public mutating func complete() { isComplete = true }
    public mutating func reopen() { isComplete = false }
}

/// One year: the review and what the year added up to.
public struct YearSnapshot: Equatable, Sendable {
    public struct TrackerYear: Equatable, Sendable {
        public let summary: TrackerSummary
        /// January to December.
        public let months: [Month]
        public init(summary: TrackerSummary, months: [Month]) { (self.summary, self.months) = (summary, months) }

        public struct Month: Equatable, Sendable {
            /// From fewer days with a value, a month says little, and one good day can make it look like the best.
            public static let enoughDays = 7
            public let summary: TrackerSummary
            /// The average, or the share of yes days. `nil` with no value.
            public let average: Double?
            public init(summary: TrackerSummary, average: Double?) { (self.summary, self.average) = (summary, average) }
            public var isFromFewDays: Bool { summary.daysRecorded < Self.enoughDays }
        }
        /// "March, 1 of 2 days", "March, 7.0 h, average of 25 days", or "March, nothing recorded".
        public func words(for month: Int, _ tracker: Tracker) -> String {
            let summary = months[month].summary, days = summary.daysRecorded
            let name = Day(year: 2000, month: month + 1, day: 1)!.monthName
            if days == 0 { return "\(name), nothing recorded" }
            let figure = summary.text(for: tracker)
            if tracker.kind == .yesNo { return "\(name), \(figure) day\(days == 1 ? "" : "s")" }
            let from = days == 1 ? "from 1 day" : "average of \(days) days"
            return "\(name), \(figure)\(tracker.kind == .scale ? " of 5" : ""), \(from)"
        }
    }
    public let life: LifeData
    public private(set) var review: AnnualReview
    /// What the review of the year before set as the focus of this one. It may be empty.
    public let focus: String
    public let actionsCompleted: Int
    public let goalsCompleted: [RecordID<Goal>]
    /// The ones let go in the year. One from before LifeOS kept that day is in the year of its target.
    public let goalsDropped: [RecordID<Goal>]
    public let reviewsCompleted: Int
    /// The weeks that there was something to review in.
    public let weeks: Int
    /// The Monday that `weeks` counts from, when it is not the year's first.
    public let weeksSince: Day?
    public let trackers: [TrackerYear]
    public init(
        life: LifeData, review: AnnualReview, focus: String = "", actionsCompleted: Int, goalsCompleted: [RecordID<Goal>],
        goalsDropped: [RecordID<Goal>] = [], reviewsCompleted: Int, weeks: Int, weeksSince: Day? = nil, trackers: [TrackerYear]
    ) {
        (self.life, self.review, self.actionsCompleted, self.goalsCompleted) =
            (life, review, actionsCompleted, goalsCompleted)
        (self.focus, self.goalsDropped) = (focus, goalsDropped)
        (self.reviewsCompleted, self.weeks, self.trackers) = (reviewsCompleted, weeks, trackers)
        self.weeksSince = weeksSince
    }
    /// Takes what the server stored in a save, before everything is read again.
    public mutating func didStore(_ review: AnnualReview) {
        if review.year == self.review.year, review.version >= self.review.version { self.review = review }
    }
    /// How many weekly reviews are complete, such as "28 of 40" and "since 30 Mar". The first year of use counts
    /// from its first week. `nil` in a year before that.
    public var reviews: (count: String, since: String?)? {
        weeks == 0 ? nil : ("\(reviewsCompleted) of \(weeks)", weeksSince.map { "since \($0.short)" })
    }
    public var notables: [Notable] { life.notables.filter { $0.markedOn.year == review.year } }
    /// The DuoCycles that start in the year.
    public var cycles: [DuoCycle] { life.duoCycles.filter { $0.start.year == review.year } }
    /// The ones there has been a chance to do something about.
    public var begunCycles: [DuoCycle] { cycles.filter { $0.start <= life.today } }
    public var priorities: [DuoCycle.Priority] { begunCycles.flatMap(\.priorities) }
}
