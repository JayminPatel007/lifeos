/// A calendar date with no time and no time zone.
public struct Day: Hashable, Comparable, Sendable {
    /// Days since 1 January 1970.
    private let number: Int

    private init(number: Int) { self.number = number }

    /// `nil` when the parts name no real date.
    public init?(year: Int, month: Int, day: Int) {
        guard (1...9999).contains(year), (1...12).contains(month), day >= 1 else { return nil }
        // Counts from 1 March, so that a leap day is the last day of its year.
        let y = month <= 2 ? year - 1 : year
        let era = y / 400
        let yearOfEra = y - era * 400
        let dayOfYear = (153 * (month > 2 ? month - 3 : month + 9) + 2) / 5 + day - 1
        let dayOfEra = yearOfEra * 365 + yearOfEra / 4 - yearOfEra / 100 + dayOfYear
        number = era * 146_097 + dayOfEra - 719_468
        guard parts == (year, month, day) else { return nil }
    }

    /// Reads `YYYY-MM-DD`.
    public init?(iso: String) {
        guard let (y, m, d) = Self.isoParts(iso) else { return nil }
        self.init(year: y, month: m, day: d)
    }
    private static func isoParts(_ text: String) -> (year: Int, month: Int, day: Int)? {
        let fields = text.split(separator: "-", omittingEmptySubsequences: false)
        guard fields.map(\.count) == [4, 2, 2],
            let y = Int(fields[0]), let m = Int(fields[1]), let d = Int(fields[2])
        else { return nil }
        return (y, m, d)
    }

    /// Why a text is not read as a date.
    public enum Unreadable: Error, Equatable {
        case notADate
        /// The month, from 1 to 12, is not that long. The year is there when another year has the day.
        case noSuchDay(Int, month: Int, year: Int? = nil)
        public var reason: String {
            switch self {
            case .notADate: "Not a date. Try 1 May."
            case .noSuchDay(let day, let month, let year):
                "\(Day.months[month - 1])\(year.map { " \($0)" } ?? "") has no \(Day.ordinal(day))."
            }
        }
    }

    /// Reads a date as people write one: `2027-05-01`, "1 May 2027", "May 1", "tomorrow", or "next Thursday".
    /// `docs/dates.md` says what each means.
    public init(written text: String, today: Day) throws(Unreadable) {
        let words = text.lowercased().split { !$0.isLetter && !$0.isNumber }.map(String.init)
        switch words {
        case ["today"]: self = today
        case ["tomorrow"]: self = today.adding(1)
        default:
            if let (y, m, d) = Self.isoParts(text.split(separator: " ").joined(separator: " ")) {
                self = try Day(named: d, month: m, year: y)
            } else if let day = Day(weekday: words, today: today) {
                self = day
            } else {
                self = try Day(words: words, today: today)
            }
        }
    }

    /// "thursday" or "next thursday"
    private init?(weekday words: [String], today: Day) {
        guard let last = words.last, let weekday = Self.weekday(last) else { return nil }
        switch words.dropLast() {
        case []: self = today.adding((weekday - today.weekday + 7) % 7)
        case ["next"]: self = today.monday.adding(7 + weekday)
        default: return nil
        }
    }
    private init(words: [String], today: Day) throws(Unreadable) {
        var words = words
        if let first = words.first, Self.weekday(first) != nil { words.removeFirst() }
        guard (2...3).contains(words.count),
            let named = words.prefix(2).firstIndex(where: { $0.first!.isLetter }), words[named].count >= 3,
            let month = Self.months.firstIndex(where: { $0.lowercased().hasPrefix(words[named]) || words[named] == "sept" && $0 == "September" }),
            let day = Self.dayNumber(words[1 - named])
        else { throw .notADate }
        if words.count == 3 {
            guard words[2].count == 4, let year = Int(words[2]) else { throw .notADate }
            try self.init(named: day, month: month + 1, year: year)
        } else {
            // 29 February can be up to eight years away.
            let coming = (0...8).lazy.compactMap { Day(year: today.year + $0, month: month + 1, day: day) }.first { $0 >= today }
            guard let coming else { throw day == 0 ? .notADate : .noSuchDay(day, month: month + 1) }
            self = coming
        }
    }
    private init(named day: Int, month: Int, year: Int) throws(Unreadable) {
        guard let real = Day(year: year, month: month, day: day) else {
            guard (1...9999).contains(year), (1...12).contains(month), day >= 1 else { throw .notADate }
            throw .noSuchDay(day, month: month, year: (month, day) == (2, 29) ? year : nil)
        }
        self = real
    }
    /// "31st"
    private static func ordinal(_ day: Int) -> String {
        let ending = (11...13).contains(day % 100) ? "th" : [1: "st", 2: "nd", 3: "rd"][day % 10] ?? "th"
        return "\(day)\(ending)"
    }
    /// "thu" to "thursday", as 0 for Monday to 6 for Sunday.
    private static func weekday(_ word: String) -> Int? {
        word.count >= 3 ? weekdays.firstIndex { $0.lowercased().hasPrefix(word) } : nil
    }
    /// "1" or "1st"
    private static func dayNumber(_ word: String) -> Int? {
        let digits = word.prefix { $0.isNumber }
        guard ["", "st", "nd", "rd", "th"].contains(word.dropFirst(digits.count)), digits.count <= 2 else { return nil }
        return Int(digits)
    }

    private var parts: (year: Int, month: Int, day: Int) {
        let z = number + 719_468
        let era = z / 146_097
        let dayOfEra = z - era * 146_097
        let yearOfEra = (dayOfEra - dayOfEra / 1460 + dayOfEra / 36_524 - dayOfEra / 146_096) / 365
        let dayOfYear = dayOfEra - (365 * yearOfEra + yearOfEra / 4 - yearOfEra / 100)
        let shifted = (5 * dayOfYear + 2) / 153
        let month = shifted < 10 ? shifted + 3 : shifted - 9
        return (yearOfEra + era * 400 + (month <= 2 ? 1 : 0), month, dayOfYear - (153 * shifted + 2) / 5 + 1)
    }

    public static func < (a: Day, b: Day) -> Bool { a.number < b.number }

    public func adding(_ days: Int) -> Day { Day(number: number + days) }
    public func days(until other: Day) -> Int { other.number - number }

    /// 0 for Monday to 6 for Sunday.
    public var weekday: Int { ((number + 3) % 7 + 7) % 7 }
    public var monday: Day { adding(-weekday) }
    public var week: [Day] { (0..<7).map(monday.adding) }

    public var iso: String {
        let (y, m, d) = parts
        func pad(_ n: Int, _ width: Int) -> String {
            String(repeating: "0", count: max(0, width - String(n).count)) + String(n)
        }
        return "\(pad(y, 4))-\(pad(m, 2))-\(pad(d, 2))"
    }

    /// "28 Jan"
    public var short: String { "\(parts.day) \(Self.months[parts.month - 1].prefix(3))" }
    /// "Thursday, 28 January", with the year when it differs from `today`'s.
    public func long(today: Day) -> String {
        let year = parts.year == today.parts.year ? "" : " \(parts.year)"
        return "\(Self.weekdays[weekday]), \(parts.day) \(Self.months[parts.month - 1])\(year)"
    }
    public var year: Int { parts.year }
    /// 1 to 12.
    public var month: Int { parts.month }
    public var dayOfMonth: Int { parts.day }
    public var firstOfMonth: Day { adding(1 - parts.day) }
    public var firstOfNextMonth: Day { firstOfMonth.adding(32).firstOfMonth }
    public var monthName: String { Self.months[parts.month - 1] }
    /// "28 Jan", with the year where it could be read as another one.
    public func short(today: Day) -> String {
        let isRecent = self <= today && days(until: today) < 330
        return year == today.year || isRecent ? short : "\(short) \(year)"
    }
    /// "25–31 January" or "29 March – 4 April"
    public static func week(_ monday: Day) -> String {
        let sunday = monday.adding(6)
        return monday.month == sunday.month
            ? "\(monday.dayOfMonth)–\(sunday.dayOfMonth) \(sunday.monthName)"
            : "\(monday.dayOfMonth) \(monday.monthName) – \(sunday.dayOfMonth) \(sunday.monthName)"
    }
    /// "28 Jan 2027", which is read as the same day whatever today is.
    public var shortWithYear: String { "\(short) \(year)" }
    /// "Wed"
    public var weekdayShort: String { String(Self.weekdays[weekday].prefix(3)) }

    private static let weekdays = [
        "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday",
    ]
    private static let months = [
        "January", "February", "March", "April", "May", "June", "July", "August", "September",
        "October", "November", "December",
    ]
}
