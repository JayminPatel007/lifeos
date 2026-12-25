/// A day of every month, 1 to 31. In a month without it, that is the last day.
public struct MonthDay: Hashable, Sendable {
    public static let all = (1...31).map { MonthDay(checked: $0) }
    public let number: Int

    public init?(_ number: Int) {
        guard (1...31).contains(number) else { return nil }
        self.number = number
    }
    private init(checked number: Int) { self.number = number }

    public func falls(on day: Day) -> Bool {
        day.dayOfMonth == number || day.dayOfMonth < number && day.adding(1).dayOfMonth == 1
    }
    /// "day 1", "day 30, or its last day", or "its last day"
    public var name: String {
        switch number {
        case 31: "its last day"
        case 29...: "day \(number), or its last day"
        default: "day \(number)"
        }
    }
}

/// The days a Routine comes by itself: some days of the week, or one day of every month. Never both.
public enum RoutineDays: Equatable, Sendable {
    /// With none of them, each Action is added by hand.
    case weekly(Weekdays)
    case monthly(MonthDay)

    public static let none = RoutineDays.weekly(Weekdays())

    public var isEmpty: Bool { self == .none }
    public func includes(_ day: Day) -> Bool {
        switch self {
        case .weekly(let days): days.includes(day)
        case .monthly(let monthDay): monthDay.falls(on: day)
        }
    }
    /// "Mon, Thu", "every month on day 1", or "added by hand"
    public var summary: String {
        switch self {
        case .weekly(let days): days.isEmpty ? "added by hand" : days.summary
        case .monthly(let day): "every month on \(day.name)"
        }
    }
}
