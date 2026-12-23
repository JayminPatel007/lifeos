/// Some of the seven days of the week. It may be none of them.
public struct Weekdays: Equatable, Sendable {
    public static let names = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
    /// 0 for Monday to 6 for Sunday.
    private var days: Set<Int>

    /// Reads ISO numbers, 1 for Monday to 7 for Sunday, and leaves out any other.
    public init(iso numbers: [Int] = []) { days = Set(numbers.map { $0 - 1 }.filter(Self.names.indices.contains)) }

    public var isoNumbers: [Int] { days.sorted().map { $0 + 1 } }
    public var isEmpty: Bool { days.isEmpty }
    public func includes(_ day: Day) -> Bool { days.contains(day.weekday) }
    public func includes(weekday: Int) -> Bool { days.contains(weekday) }
    public mutating func toggle(weekday: Int) { days.formSymmetricDifference([weekday]) }

    /// "every day", "Monday to Friday", or "Mon, Thu"
    public var summary: String {
        switch days {
        case Set(0...6): "every day"
        case Set(0...4): "Monday to Friday"
        default: days.sorted().map { Self.names[$0].prefix(3) }.joined(separator: ", ")
        }
    }
}
