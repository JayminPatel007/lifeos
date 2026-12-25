/// What someone typed for a new Action, with the day, the time, and the deadline that end it taken out of the title.
/// `docs/dates.md` has the rule. It would rather leave a day in the title than take a word that belongs there.
public struct WrittenAction: Equatable, Sendable {
    public let title: String
    /// `nil` when the title has none, so the Action is for the open day.
    public private(set) var day: Day?
    public private(set) var time: TimeOfDay?
    /// It says nothing about the day to do it.
    public let deadline: Day?
    /// What the title could be instead, when it says that it repeats. Its days then stay in it.
    public let routine: WrittenRoutine?

    /// `kept` is the start of `text` that stays in the title, whatever it says.
    public init(_ text: String, keeping kept: String = "", today: Day) {
        var words = text.split(whereSeparator: \.isWhitespace).map(String.init)
        let first = text.hasPrefix(kept) ? kept.split(whereSeparator: \.isWhitespace).count : 0
        routine = WrittenRoutine(words, from: first)
        guard routine == nil else {
            deadline = nil
            guard let found = Self.timeBesideDays(words, from: first, today: today) else {
                title = text
                return
            }
            time = found.time
            title = (words[..<found.range.lowerBound] + words[found.range.upperBound...]).joined(separator: " ")
            return
        }
        let due = Self.deadline(of: words, from: first, today: today)
        deadline = due?.day
        if let due { words.removeSubrange(due.start...) }
        var rest = words[...]
        while let found = Self.last(of: rest, from: first, today: today) {
            // A name such as "Freaky Friday" is no day, unless a time follows it.
            if found.isLikeAName && time == nil { break }
            // A second day or time makes it a list or a range.
            if found.day != nil && day != nil || found.time != nil && time != nil {
                (day, time, rest) = (nil, nil, words[...])
                break
            }
            (day, time) = (found.day ?? day, found.time ?? time)
            rest = rest.prefix(found.start)
        }
        if Self.needsWhatFollows(rest) { (day, time, rest) = (nil, nil, words[...]) }
        var left = Array(rest)
        if time == nil, day == nil, let found = Self.timeInside(words, from: first) {
            time = found.time
            left = Array(words[..<found.range.lowerBound] + words[found.range.upperBound...])
        }
        title = day == nil && time == nil && deadline == nil ? text : left.joined(separator: " ")
    }

    /// "by 31 Jan" at the very end, and where it starts.
    private static func deadline(of words: [String], from first: Int, today: Day) -> (day: Day, start: Int)? {
        guard let by = words.lastIndex(where: { $0.lowercased() == "by" }), by >= first,
            let day = day(words[(by + 1)...], today: today), !lacksItsEnd(words[..<by], unless: ["in", "on"])
        else { return nil }
        return (day, by)
    }

    private struct Found {
        /// Where its words start, with the "on" or "at" before them.
        var start: Int, day: Day? = nil, time: TimeOfDay? = nil, isLikeAName = false
    }

    private static func last(of words: ArraySlice<String>, from first: Int, today: Day) -> Found? {
        // "Saturday, 1 May 2027" has the most words.
        for count in stride(from: min(4, words.count - first), to: 0, by: -1) {
            let start = words.endIndex - count, before = start > first ? words[start - 1].lowercased() : ""
            let own = words[start...]
            guard own.allSatisfy(isPlain) else { continue }
            if let time = time(own) { return Found(start: before == "at" ? start - 1 : start, time: time) }
            guard let day = day(own, today: today) else { continue }
            let text = own.joined(separator: " ")
            if before == "on" { return Found(start: start - 1, day: day) }
            // These are words of their own, as in "get some sun".
            if count == 1, ["sat", "sun", "wed"].contains(text.lowercased()) { return nil }
            let isLikeAName = count == 1 && start > 1 && isCapitalised(text) && isCapitalised(words[start - 1])
            return Found(start: start, day: day, isLikeAName: isLikeAName)
        }
        return nil
    }

    private static func day(_ words: ArraySlice<String>, today: Day) -> Day? {
        // "In 3 weeks" can say how long something may take.
        guard words.allSatisfy(isPlain), words.first?.lowercased() != "in" else { return nil }
        return (try? Day(written: words.joined(separator: " "), today: today)).flatMap { $0 >= today ? $0 : nil }
    }

    /// The time at the end of a title that repeats, or before its "every".
    private static func timeBesideDays(_ words: [String], from first: Int, today: Day) -> (time: TimeOfDay, range: Range<Int>)? {
        if let found = last(of: words[...], from: first, today: today), let time = found.time { return (time, found.start..<words.endIndex) }
        return timeInside(words, from: first)
    }

    /// The only "at 12:00" before the end of the title.
    private static func timeInside(_ words: [String], from first: Int) -> (time: TimeOfDay, range: Range<Int>)? {
        var found: [(TimeOfDay, Range<Int>)] = []
        for at in words.indices.dropFirst(max(first, 1)) where words[at].lowercased() == "at" && !isInQuotes(at, of: words) {
            for count in [2, 1] where at + count < words.count - 1 {
                let own = words[(at + 1)...(at + count)]
                guard own.allSatisfy(isPlain), let time = time(own) else { continue }
                found.append((time, at..<(at + count + 1)))
                break
            }
        }
        return found.count == 1 ? found[0] : nil
    }

    /// Whether a title of `words` would lack its end, so what followed belongs to it.
    private static func needsWhatFollows(_ words: ArraySlice<String>) -> Bool {
        let end = words.suffix(2).map { $0.lowercased() }
        // "Every other friday" and "every 2nd friday" are not about the coming one.
        let isEveryOther = end.first == "every" && (someOf.contains(end.last!) || end.last!.first?.isNumber == true)
        return lacksItsEnd(words) || isEveryOther || words.count == 1 && aboutADay.contains(words[words.startIndex].lowercased())
    }
    /// `closing` are words that end a title after all, as in "Hand the form in by Friday".
    static func lacksItsEnd(_ words: ArraySlice<String>, unless closing: Set<String> = []) -> Bool {
        guard let last = words.last?.lowercased() else { return true }
        return leadingOn.subtracting(closing).contains(last) || last.allSatisfy { !$0.isLetter && !$0.isNumber }
    }
    private static let leadingOn: Set = [
        "a", "about", "after", "almost", "an", "and", "at", "before", "between", "by", "every", "each", "for", "from", "in", "last",
        "nearly", "of", "on", "or", "since", "than", "the", "this", "till", "to", "until", "with",
    ]
    private static let someOf: Set = ["other", "first", "second", "third", "fourth"]
    /// "Plan tomorrow" is about tomorrow, not for it.
    private static let aboutADay: Set = ["plan", "prepare", "review"]

    /// "3.30" could be an amount, so a time has a colon, or am or pm.
    static func time(_ words: ArraySlice<String>) -> TimeOfDay? {
        guard let last = words.last, words.count == 1 || words.count == 2 && last.first?.isLetter == true else { return nil }
        let text = words.joined(separator: " ")
        return text.contains(":") || text.contains(where: \.isLetter) ? TimeOfDay(written: text) : nil
    }
    private static func isPlain(_ word: String) -> Bool { word.allSatisfy { $0.isLetter || $0.isNumber || ":.,-".contains($0) } }
    private static func isCapitalised(_ word: String) -> Bool { word.first?.isUppercase == true }
    private static func isInQuotes(_ index: Int, of words: [String]) -> Bool {
        !words[..<index].joined().filter { "\"“”".contains($0) }.count.isMultiple(of: 2)
    }
}
