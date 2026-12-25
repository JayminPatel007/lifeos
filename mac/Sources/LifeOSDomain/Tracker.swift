import Foundation

public enum TrackedValue: Equatable, Sendable {
    /// Exact decimal text, such as "7.5".
    case number(String)
    case scale(Int)
    case yesNo(Bool)
}

public struct Tracker: Identifiable, Equatable, Sendable {
    public enum Kind: Equatable, Sendable {
        case number(unit: String, decimals: Int)
        case scale
        case yesNo
    }

    public enum Invalid: Error, Equatable {
        case notANumber
        case tooManyDecimals(allowed: Int)
        public var reason: String {
            switch self {
            case .notANumber: "Not a number"
            case .tooManyDecimals(0): "Whole numbers only"
            case .tooManyDecimals(1): "At most 1 decimal place"
            case .tooManyDecimals(let allowed): "At most \(allowed) decimal places"
            }
        }
    }

    public let id: RecordID<Tracker>
    public let name: String
    public let kind: Kind
    public let isArchived: Bool
    public let position: Int
    public let version: Int64

    public static let maxActive = 8

    public init(
        id: RecordID<Tracker> = RecordID(), name: String, kind: Kind, isArchived: Bool = false, position: Int = 0,
        version: Int64 = 0
    ) {
        (self.id, self.name, self.kind, self.isArchived, self.position, self.version) =
            (id, name, kind, isArchived, position, version)
    }

    /// The same Tracker with a change that the server allows. The kind never changes.
    public func with(name: String? = nil, isArchived: Bool? = nil, position: Int? = nil) -> Tracker {
        Tracker(
            id: id, name: name ?? self.name, kind: kind, isArchived: isArchived ?? self.isArchived,
            position: position ?? self.position, version: version)
    }

    /// Why `name` cannot be used, or `nil`.
    public static func problem(withName name: String, among trackers: [Tracker], except id: RecordID<Tracker>? = nil)
        -> String?
    {
        let trimmed = name.trimmingCharacters(in: .whitespaces)
        if trimmed.isEmpty { return "Name is required" }
        if trimmed.count > 40 { return "Longer than 40 characters" }
        return trackers.first { $0.id != id && $0.name.lowercased() == trimmed.lowercased() }
            .map { "Another Tracker is named \($0.name)." }
    }

    public var isNumber: Bool { if case .number = kind { true } else { false } }
    public var kindName: String {
        switch kind {
        case .number: "Number"
        case .scale: "Scale"
        case .yesNo: "Yes/No"
        }
    }
    /// "h, 1 decimal place"
    public var detail: String {
        switch kind {
        case .number(let unit, let decimals):
            [unit, decimals == 0 ? "whole numbers" : decimals == 1 ? "1 decimal place" : "\(decimals) decimal places"]
                .filter { !$0.isEmpty }.joined(separator: ", ")
        case .scale: "1 to 5"
        case .yesNo: ""
        }
    }

    /// A number with the decimal places of this Tracker, such as "2.0".
    public func padded(_ text: String) -> String {
        guard case .number(_, let decimals) = kind, decimals > 0 else { return text }
        let places = text.split(separator: ".").dropFirst().first?.count ?? 0
        guard places < decimals else { return text }
        return text + (places == 0 ? "." : "") + String(repeating: "0", count: decimals - places)
    }

    /// "7.0 h"
    func text(ofNumber text: String) -> String {
        if case .number(let unit, _) = kind, !unit.isEmpty { "\(padded(text)) \(unit)" } else { padded(text) }
    }

    /// What is usual for this Number Tracker, such as "6.8 h", when `value` is so far
    /// above it that it looks like a slip. `nil` for a value to believe, and while there
    /// are too few `earlier` ones to tell.
    ///
    /// A number without its decimal point is ten times too large. That is still five
    /// times the usual one on a day with half of it.
    public func usual(ratherThan value: TrackedValue?, after earlier: [TrackedValue]) -> String? {
        func number(_ value: TrackedValue?) -> Decimal? {
            if case .number(let text) = value { Decimal(string: text) } else { nil }
        }
        // A day with none of it does not say how much is usual.
        let sizes = earlier.compactMap(number).filter { $0 != 0 }.sorted { abs($0) < abs($1) }
        guard case .number = kind, let new = number(value), sizes.count >= 3 else { return nil }
        // The middle one, so that an earlier slip does not count.
        let usual = sizes[(sizes.count - 1) / 2]
        return abs(new) >= 5 * abs(usual) ? text(ofNumber: "\(usual)") : nil
    }

    /// Why `text` is not a value of this Number Tracker, or `nil`.
    public func problem(withNumber text: String) -> String? {
        guard case .number(_, let decimals) = kind else { return nil }
        do throws(Invalid) { _ = try Self.number(from: text, decimals: decimals) } catch { return error.reason }
        return nil
    }

    /// Reads what was typed into a Number Tracker. `nil` when it is blank.
    public static func number(from raw: String, decimals: Int) throws(Invalid) -> TrackedValue? {
        let text = raw.trimmingCharacters(in: .whitespaces)
        if text.isEmpty { return nil }
        guard text.wholeMatch(of: /-?\d{1,9}(\.\d+)?/) != nil else { throw .notANumber }
        let places = text.split(separator: ".").dropFirst().first?.count ?? 0
        guard places <= decimals else { throw .tooManyDecimals(allowed: decimals) }
        return .number(text)
    }
}

/// One Tracker over a period, such as a week or a year.
public struct TrackerSummary: Equatable, Sendable {
    public let tracker: RecordID<Tracker>
    public let daysRecorded: Int
    /// Exact decimal text. `nil` for a Yes/No Tracker or with no value.
    public let average: String?
    public let yesDays: Int?
    public init(tracker: RecordID<Tracker>, daysRecorded: Int, average: String?, yesDays: Int?) {
        (self.tracker, self.daysRecorded, self.average, self.yesDays) = (tracker, daysRecorded, average, yesDays)
    }
    /// "7.0 h", "3.3", or "3 of 4". Empty with no value.
    public func text(for tracker: Tracker) -> String {
        if daysRecorded == 0 { return "" }
        if let yesDays { return "\(yesDays) of \(daysRecorded)" }
        return average.map(tracker.text(ofNumber:)) ?? ""
    }
}

/// Every Tracker over the four weeks that end on one day: how a Goal that names one is going.
/// Whole weeks, so that each weekday counts the same.
public struct RecentTrackers: Equatable, Sendable {
    public static let weeks = 4
    /// The last value of a Tracker, however long ago.
    public struct Latest: Equatable, Sendable {
        public let tracker: RecordID<Tracker>
        public let day: Day
        public let value: TrackedValue
        public init(tracker: RecordID<Tracker>, day: Day, value: TrackedValue) {
            (self.tracker, self.day, self.value) = (tracker, day, value)
        }
    }
    public let until: Day
    private let summaries: [TrackerSummary]
    /// By `until`.
    private let latest: [Latest]
    public init(until: Day, summaries: [TrackerSummary], latest: [Latest] = []) {
        (self.until, self.summaries, self.latest) = (until, summaries, latest)
    }

    public static func days(until day: Day) -> ClosedRange<Day> { day.adding(1 - weeks * 7)...day }

    /// "8 of 20", with the day unless it is `until`, such as "8 of 20 on 12 Jan". Before the first value, "20 to reach".
    func progress(of tracker: Tracker, to reach: String, today: Day) -> String {
        guard let last = latest.first(where: { $0.tracker == tracker.id }), case .number(let number) = last.value else {
            return "\(tracker.text(ofNumber: reach)) to reach"
        }
        let when = last.day == until ? "" : " on \(last.day.short(today: today))"
        return "\(tracker.padded(number)) of \(tracker.text(ofNumber: reach))\(when)"
    }

    /// "Sleep 7.0 h, average of 25 days in the last 4 weeks", "Energy 3.3 of 5, average of …",
    /// or "Ran 12 of 20 days in …". The days say how much the figure tells.
    func text(for tracker: Tracker, today: Day) -> String {
        let period = until == today ? "in the last \(Self.weeks) weeks" : "in the \(Self.weeks) weeks to \(until.short(today: today))"
        let name = tracker.isArchived ? "\(tracker.name), archived," : tracker.name
        guard let summary = summaries.first(where: { $0.tracker == tracker.id }), summary.daysRecorded > 0 else {
            return "\(tracker.name), \(tracker.isArchived ? "archived, " : "")nothing recorded \(period)"
        }
        let figure = summary.text(for: tracker), count = summary.daysRecorded, days = count == 1 ? "day" : "days"
        let from = count == 1 ? "from 1 day" : "average of \(count) days"
        return switch tracker.kind {
        case .number: "\(name) \(figure), \(from) \(period)"
        case .scale: "\(name) \(figure) of 5, \(from) \(period)"
        case .yesNo: "\(name) \(figure) \(days) \(period)"
        }
    }
}

/// Every Tracker week by week: is it getting better?
public struct TrackerWeeks: Equatable, Sendable {
    public struct Row: Identifiable, Equatable, Sendable {
        public var id: RecordID<Tracker> { tracker.id }
        public let tracker: Tracker
        /// One per week, such as "6.9", "3.0", or "3 of 5". Empty for a week with no value.
        public let figures: [String]
        /// "Sleep, week of 4 Jan 6.9 h, …"
        public let words: String
    }
    /// `nil` for the last eight weeks, which stand in for the DuoCycle that there is not.
    public let cycle: DuoCycle?
    public let mondays: [Day]
    private let summaries: [Day: [TrackerSummary]]
    public init(of cycle: DuoCycle?, _ summaries: [Day: [TrackerSummary]]) {
        (self.cycle, mondays, self.summaries) = (cycle, summaries.keys.sorted(), summaries)
    }

    /// The weeks of the DuoCycle that have begun, or the last eight without one.
    public static func mondays(of cycle: DuoCycle?, today: Day) -> [Day] {
        guard let cycle else { return (0..<DuoCycle.weeks).reversed().map { today.monday.adding($0 * -7) } }
        return cycle.weekStarts.filter { $0 <= today }
    }

    /// The Trackers with a value in one of the weeks, in the order of `trackers`.
    public func rows(_ trackers: [Tracker]) -> [Row] {
        trackers.compactMap { tracker in
            let weeks = mondays.map { monday in summaries[monday]?.first { $0.tracker == tracker.id && $0.daysRecorded > 0 } }
            guard weeks.contains(where: { $0 != nil }) else { return nil }
            let words = zip(mondays, weeks).compactMap { monday, week in week.map { "week of \(monday.short) \($0.text(for: tracker))" } }
            return Row(
                tracker: tracker, figures: weeks.map { $0.map { Self.figure($0, tracker) } ?? "" },
                words: ([tracker.name] + words).joined(separator: ", "))
        }
    }
    /// Without the unit, and with as many decimal places in every week.
    private static func figure(_ week: TrackerSummary, _ tracker: Tracker) -> String {
        guard let average = week.average else { return week.text(for: tracker) }
        return tracker.kind == .scale && !average.contains(".") ? "\(average).0" : tracker.padded(average)
    }
}
