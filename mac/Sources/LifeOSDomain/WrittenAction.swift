/// What someone typed for a new Action, with the day and the time that end it taken out of the title.
/// `docs/dates.md` has the rule. It would rather leave a day in the title than take a word that belongs there.
public struct WrittenAction: Equatable, Sendable {
    public let title: String
    /// `nil` when the title has none, so the Action is for the open day.
    public private(set) var day: Day?
    public private(set) var time: TimeOfDay?

    /// `kept` is the start of `text` that stays in the title, whatever it says.
    public init(_ text: String, keeping kept: String = "", today: Day) {
        let words = text.split(whereSeparator: \.isWhitespace).map(String.init)
        let first = text.hasPrefix(kept) ? kept.split(whereSeparator: \.isWhitespace).count : 0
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
        title = day == nil && time == nil ? text : left.joined(separator: " ")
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
            // "In 3 weeks" can say how long something may take.
            if own.first?.lowercased() == "in" { continue }
            let text = own.joined(separator: " ")
            if let time = time(own) { return Found(start: before == "at" ? start - 1 : start, time: time) }
            guard let day = try? Day(written: text, today: today), day >= today else { continue }
            if before == "on" { return Found(start: start - 1, day: day) }
            // These are words of their own, as in "get some sun".
            if count == 1, ["sat", "sun", "wed"].contains(text.lowercased()) { return nil }
            let isLikeAName = count == 1 && start > 1 && isCapitalised(text) && isCapitalised(words[start - 1])
            return Found(start: start, day: day, isLikeAName: isLikeAName)
        }
        return nil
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
        guard let last = words.last?.lowercased() else { return true }
        return leadingOn.contains(last) || last.allSatisfy { !$0.isLetter && !$0.isNumber }
            || words.count == 1 && aboutADay.contains(last)
    }
    private static let leadingOn: Set = [
        "a", "about", "after", "an", "and", "at", "before", "between", "by", "every", "each", "for", "from", "in", "last", "of",
        "on", "or", "since", "than", "the", "this", "till", "to", "until", "with",
    ]
    /// "Plan tomorrow" is about tomorrow, not for it.
    private static let aboutADay: Set = ["plan", "prepare", "review"]

    /// "3.30" could be an amount, so a time has a colon, or am or pm.
    private static func time(_ words: ArraySlice<String>) -> TimeOfDay? {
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
