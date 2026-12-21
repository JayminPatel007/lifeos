/// Eight weeks from a Monday.
public struct DuoCycle: Equatable, Sendable {
    public static let weeks = 8
    public let start: Day
    public init(start: Day) { self.start = start }

    public var lastDay: Day { start.adding(Self.weeks * 7 - 1) }
    /// The days after `today`, so the last day has none left.
    public func daysLeft(after today: Day) -> Int { max(0, today.days(until: lastDay)) }
    public var weekStarts: [Day] { (0..<Self.weeks).map { start.adding($0 * 7) } }
}
