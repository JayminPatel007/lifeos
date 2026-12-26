import Foundation

/// How well a command fits what is typed in the palette. The best comes first.
public enum CommandMatch: Int, Comparable, Sendable {
    /// Every typed word is a whole word of the title.
    case wholeWords
    /// Every typed word starts a word of the title.
    case title
    /// Some typed word only starts one of the other words that the command is found by.
    case otherWords

    public static func < (a: CommandMatch, b: CommandMatch) -> Bool { a.rawValue < b.rawValue }

    /// Asks for nothing in "add a book". As the last word, it may be the start of another one.
    private static let articles: Set = ["a", "an", "the"]

    /// `nil` when a typed word starts none of the words. Case, accents, and articles do not matter.
    public init?(_ typed: String, title: String, alsoFoundBy: [String]) {
        let written = Self.words(of: typed), title = Self.words(of: title), other = alsoFoundBy.flatMap(Self.words)
        guard let last = written.last else { return nil }
        let typed = written.dropLast().filter { !Self.articles.contains($0) } + [last]
        func each(_ isFound: (String) -> Bool) -> Bool { typed.allSatisfy(isFound) }
        if each(title.contains) {
            self = .wholeWords
        } else if each({ word in title.contains { $0.hasPrefix(word) } }) {
            self = .title
        } else if each({ word in (title + other).contains { $0.hasPrefix(word) } }) {
            self = .otherWords
        } else {
            return nil
        }
    }

    /// The items that `typed` finds, best first, and as equals in the order they came in.
    /// Only when no words match, it is taken for the first letters of a title, so that "na" finds New Action.
    public static func find<Item>(_ typed: String, in items: [Item], title: (Item) -> String, alsoFoundBy: (Item) -> [String]) -> [Item] {
        let fitting = fitting(typed, in: items, title: title, alsoFoundBy: alsoFoundBy)
        if !fitting.isEmpty { return fitting }
        let letters = words(of: typed).joined()
        guard !letters.isEmpty else { return [] }
        return items.filter { String(words(of: title($0)).compactMap(\.first)).contains(letters) }
    }

    /// As `find`, but by words alone.
    public static func fitting<Item>(
        _ typed: String, in items: [Item], title: (Item) -> String, alsoFoundBy: (Item) -> [String] = { _ in [] }
    ) -> [Item] {
        items.enumerated().compactMap { index, item in
            CommandMatch(typed, title: title(item), alsoFoundBy: alsoFoundBy(item)).map { (match: $0, index: index, item: item) }
        }.sorted { ($0.match, $0.index) < ($1.match, $1.index) }.map(\.item)
    }

    private static func words(of text: String) -> [String] {
        text.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil)
            .split { !$0.isLetter && !$0.isNumber }.map(String.init)
    }
}
