import Foundation

/// Finds what you half remember in the titles, texts, and interactions of the Knowledge zone.
public struct KnowledgeSearch: Equatable, Sendable {
    public struct Hit: Identifiable, Equatable, Sendable {
        public enum Item: Equatable, Sendable {
            case topic(Topic), neuroBit(NeuroBit), person(Person), interaction(Interaction, with: Person)
        }
        public let item: Item
        /// One line of its text, from just before what was found.
        public let excerpt: String
        public var id: UUID {
            switch item {
            case .topic(let topic): topic.id.uuid
            case .neuroBit(let bit): bit.id.uuid
            case .person(let person): person.id.uuid
            case .interaction(let interaction, _): interaction.id.uuid
            }
        }
        /// An interaction has the name of its Person.
        public var title: String {
            switch item {
            case .topic(let topic): topic.title
            case .neuroBit(let bit): bit.title
            case .person(let person), .interaction(_, let person): person.name
            }
        }
    }

    /// Those with every word in the title first. Then Topics, NeuroBits, People, and interactions, newest first.
    public let hits: [Hit]

    /// Each word of `query` has to be there, in any order, whatever its case and accents.
    public init(_ query: String, topics: [Topic], in knowledge: KnowledgeData) {
        let words = query.split(whereSeparator: \.isWhitespace).map(String.init)
        guard !words.isEmpty else {
            hits = []
            return
        }
        func hit(_ item: Hit.Item, _ texts: [String]) -> Hit? {
            let found = Hit(item: item, excerpt: Self.excerpt(of: texts, words))
            return words.allSatisfy { word in ([found.title] + texts).contains { $0.has(word) } } ? found : nil
        }
        let talks = knowledge.people.flatMap { person in knowledge.interactions(with: person.id).map { ($0, person) } }
            // A name alone finds the Person, not everything they said.
            .filter { talk, _ in words.contains(where: talk.note.has) }
            .sorted { $0.0.on > $1.0.on }
        let found =
            topics.compactMap { hit(.topic($0), [$0.details]) }
            + knowledge.neuroBits.compactMap { hit(.neuroBit($0), [$0.body, $0.url]) }
            + knowledge.people.compactMap { hit(.person($0), [$0.note]) }
            + talks.compactMap { hit(.interaction($0, with: $1), [$0.note]) }
        let isNamed = { (hit: Hit) in words.allSatisfy(hit.title.has) }
        hits = found.filter(isNamed) + found.filter { !isNamed($0) }
    }

    private static func excerpt(of texts: [String], _ words: [String]) -> String {
        for text in texts {
            let line = text.split(whereSeparator: \.isWhitespace).joined(separator: " ")
            guard let first = words.compactMap({ line.place(of: $0)?.lowerBound }).min() else { continue }
            guard let start = line.index(first, offsetBy: -40, limitedBy: line.startIndex), start > line.startIndex
            else { return line }
            // Starts with a whole word.
            let space = line[start..<first].firstIndex(of: " ").map(line.index(after:)) ?? first
            return "…" + line[space...]
        }
        return texts.first { !$0.isEmpty }.map { $0.split(whereSeparator: \.isWhitespace).joined(separator: " ") } ?? ""
    }
}

extension String {
    fileprivate func place(of word: String) -> Range<Index>? {
        range(of: word, options: [.caseInsensitive, .diacriticInsensitive])
    }
    fileprivate func has(_ word: String) -> Bool { place(of: word) != nil }
}
