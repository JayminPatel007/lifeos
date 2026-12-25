import Foundation

/// Eight weeks from a Monday, toward one to three priorities.
public struct DuoCycle: Identifiable, Equatable, Sendable {
    public static let weeks = 8
    public static let maxPriorities = 3

    public struct Priority: Equatable, Sendable {
        public let title: String
        public let goal: RecordID<Goal>?
        public var isAchieved: Bool
        public init(title: String, goal: RecordID<Goal>? = nil, isAchieved: Bool = false) {
            (self.title, self.goal, self.isAchieved) = (title, goal, isAchieved)
        }
    }

    public enum Invalid: Error, Equatable {
        case unreadable(Day.Unreadable)
        /// `before` is the Monday of that week.
        case notAMonday(before: Day)
        case overlaps(DuoCycle)
        case noPriority
        public var reason: String {
            switch self {
            case .unreadable(let why): why.reason
            case .notAMonday(let monday): "A DuoCycle starts on a Monday. Try \(monday.dayOfMonth) \(monday.monthName)."
            case .overlaps(let other): "This overlaps the DuoCycle of \(other.range)."
            case .noPriority: "Name at least one priority."
            }
        }
    }

    public let id: RecordID<DuoCycle>
    public private(set) var start: Day
    public private(set) var priorities: [Priority]
    public let version: Int64

    /// A stored DuoCycle.
    public init(id: RecordID<DuoCycle> = RecordID(), start: Day, priorities: [Priority] = [], version: Int64 = 0) {
        (self.id, self.start, self.priorities, self.version) = (id, start, priorities, version)
    }

    /// A new one from what was typed. Priorities without a title are left out.
    public static func new(start raw: String, today: Day, priorities: [Priority], existing: [DuoCycle]) throws(Invalid) -> DuoCycle {
        let start = try checkedStart(raw, today: today, existing: existing)
        let named = Self.named(priorities)
        guard !named.isEmpty else { throw .noPriority }
        return DuoCycle(start: start, priorities: named)
    }

    public static func checkedStart(_ raw: String, today: Day, existing: [DuoCycle]) throws(Invalid) -> Day {
        let start: Day
        do { start = try Day(written: raw, today: today) } catch { throw .unreadable(error) }
        guard start.weekday == 0 else { throw .notAMonday(before: start.monday) }
        if let other = existing.first(where: { $0.overlaps(from: start) }) { throw .overlaps(other) }
        return start
    }

    private static func named(_ priorities: [Priority]) -> [Priority] {
        priorities.compactMap { p in
            let title = p.title.trimmingCharacters(in: .whitespacesAndNewlines)
            return title.isEmpty ? nil : Priority(title: title, goal: p.goal, isAchieved: p.isAchieved)
        }
    }

    /// Whether it still can move to another Monday, or go away. Later there are weeks to look back on.
    public func isAhead(of today: Day) -> Bool { start > today }

    /// Another start, titles, or Goals, from what was typed. The start stays once it has begun, and the server
    /// refuses other titles and Goals from week 2 on.
    public mutating func replan(
        start raw: String, today: Day, priorities new: [Priority], existing: [DuoCycle]
    ) throws(Invalid) {
        let start = isAhead(of: today) ? try Self.checkedStart(raw, today: today, existing: existing.filter { $0.id != id }) : start
        let named = Self.named(new)
        guard !named.isEmpty else { throw .noPriority }
        (self.start, priorities) = (start, named)
    }

    public mutating func toggleAchieved(_ index: Int) { priorities[index].isAchieved.toggle() }

    public var lastDay: Day { start.adding(Self.weeks * 7 - 1) }
    /// Whether it shares a day with a DuoCycle from `start`.
    public func overlaps(from start: Day) -> Bool { self.start <= start.adding(Self.weeks * 7 - 1) && start <= lastDay }
    /// The days after `today`, so the last day has none left.
    public func daysLeft(after today: Day) -> Int { max(0, today.days(until: lastDay)) }
    public var weekStarts: [Day] { (0..<Self.weeks).map { start.adding($0 * 7) } }
    public func contains(_ day: Day) -> Bool { start <= day && day <= lastDay }
    public func week(of day: Day) -> Int { start.days(until: day) / 7 }
    /// The day the titles and Goals lock.
    public var lockDay: Day { start.adding(7) }
    public func isLocked(on day: Day) -> Bool { day >= lockDay }
    public var achieved: Int { priorities.count(where: \.isAchieved) }
    /// "2 of 3 achieved"
    public var score: String { "\(achieved) of \(priorities.count) achieved" }
    /// "4 Jan – 28 Feb"
    public var range: String { "\(start.short) – \(lastDay.short)" }
    /// With the year where it could be read as another one: "7 Sep – 1 Nov 2025".
    public func range(today: Day) -> String { "\(start.short) – \(lastDay.short(today: today))" }
}

/// What was written about a DuoCycle that is over.
public struct DuoCycleReview: Equatable, Sendable {
    public static let maxCharacters = AnnualReview.maxCharacters
    public let cycle: RecordID<DuoCycle>
    public private(set) var notes: String
    public private(set) var isComplete: Bool
    public let version: Int64
    public init(cycle: RecordID<DuoCycle>, notes: String = "", isComplete: Bool = false, version: Int64 = 0) {
        (self.cycle, self.notes, self.isComplete, self.version) = (cycle, notes, isComplete, version)
    }
    /// A complete review is read-only until it is reopened.
    public mutating func write(_ text: String) { if !isComplete { notes = text } }
    public mutating func complete() { isComplete = true }
    public mutating func reopen() { isComplete = false }
}
