/// A minute of the day, such as 15:30.
public struct TimeOfDay: Comparable, Hashable, Sendable {
    private let minutes: Int

    public init?(hour: Int, minute: Int) {
        guard (0..<24).contains(hour), (0..<60).contains(minute) else { return nil }
        minutes = hour * 60 + minute
    }

    /// Reads a time as people write one: "15:30", "9:05", "3:30 pm", or "3pm". A bare "3" is not a time.
    public init?(written text: String) {
        guard
            let match = text.lowercased().split(separator: " ").joined().wholeMatch(
                of: #/([0-9]{1,2})(?:[:.]([0-9]{2}))?(am|pm|a\.m\.|p\.m\.)?/#),
            var hour = Int(match.1)
        else { return nil }
        if let half = match.3 {
            guard (1...12).contains(hour) else { return nil }
            hour = hour % 12 + (half.hasPrefix("p") ? 12 : 0)
        } else if match.2 == nil {
            return nil
        }
        self.init(hour: hour, minute: match.2.flatMap { Int($0) } ?? 0)
    }

    public var hour: Int { minutes / 60 }
    public var minute: Int { minutes % 60 }
    /// "15:30"
    public var text: String { "\(minutes < 600 ? "0" : "")\(minutes / 60):\(paddedMinute)" }
    /// "3:30 pm"
    public var halfDayText: String {
        "\((minutes / 60 + 11) % 12 + 1):\(paddedMinute) \(minutes < 720 ? "am" : "pm")"
    }
    private var paddedMinute: String { (minutes % 60 < 10 ? "0" : "") + String(minutes % 60) }

    public static func < (a: TimeOfDay, b: TimeOfDay) -> Bool { a.minutes < b.minutes }
}
