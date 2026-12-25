/// A title for a new Action that says it repeats, such as "Water the plants every Sunday", as the Routine it asks for.
/// `docs/dates.md` has the rule. There is none when a Routine could not come on just those days.
public struct WrittenRoutine: Equatable, Sendable {
    public let title: String
    public let days: RoutineDays

    /// Only the words from `first` on are read.
    init?(_ words: [String], from first: Int) {
        let every = words.indices.filter { words[$0].lowercased() == "every" }
        guard every.count == 1, let start = every.first, start >= first else { return nil }
        let own = words[..<start], after = words[(start + 1)...]
        guard !WrittenAction.lacksItsEnd(own, unless: ["in", "on"]) else { return nil }
        for end in after.indices.reversed() {
            guard let days = Self.days(after[...end]) else { continue }
            let rest = after[(end + 1)...], time = rest.first?.lowercased() == "at" ? rest.dropFirst() : rest
            // A Routine has no time, so that stays in its title.
            guard rest.isEmpty || WrittenAction.time(time) != nil else { return nil }
            var title = own.joined(separator: " ")
            if title.hasSuffix(",") { title.removeLast() }
            (self.title, self.days) = (([title] + rest).joined(separator: " "), days)
            return
        }
        return nil
    }

    /// What follows "every": "day", "weekday", "mon, wed and fri", "1st", or "month on the 1st".
    private static func days(_ words: ArraySlice<String>) -> RoutineDays? {
        let parts = words.joined(separator: " ").lowercased().split { " ,/".contains($0) }.map(String.init)
        switch parts {
        case ["day"]: return .weekly(Weekdays(iso: Array(1...7)))
        case ["weekday"]: return .weekly(Weekdays(iso: Array(1...5)))
        default: break
        }
        if let day = monthDay(parts) { return .monthly(day) }
        // "Every monday and" is not finished.
        guard let last = parts.last, Day.weekday(last) != nil else { return nil }
        let weekdays = parts.filter { !["and", "&"].contains($0) }.map(Day.weekday)
        return weekdays.contains(nil) ? nil : .weekly(Weekdays(iso: weekdays.compactMap { $0.map { $0 + 1 } }))
    }
    /// "1st", "1st of the month", or "month on the 1st"
    private static func monthDay(_ parts: [String]) -> MonthDay? {
        var parts = parts
        if parts.starts(with: ["month", "on"]) { parts.removeFirst(parts.count == 4 && parts[2] == "the" ? 3 : 2) }
        if parts.count == 4, parts.suffix(3) == ["of", "the", "month"] { parts.removeLast(3) }
        // A bare number after "every" can count anything.
        guard parts.count == 1, parts[0].last?.isLetter == true else { return nil }
        return Day.dayNumber(parts[0]).flatMap(MonthDay.init)
    }
}
