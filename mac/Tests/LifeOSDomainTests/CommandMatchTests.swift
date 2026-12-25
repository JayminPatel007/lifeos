import LifeOSDomain
import Testing

private let commands: [(title: String, alsoFoundBy: [String])] = [
    ("Open the weekly review", ["notes"]), ("Go to Week", ["priorities"]), ("Go to Café society", []),
    ("New Action", ["add", "task"]), ("New Topic", ["add"]), ("Go to NeuroBits", ["media", "notes"]),
]
private func find(_ typed: String) -> [String] {
    CommandMatch.find(typed, in: commands, title: \.title, alsoFoundBy: \.alsoFoundBy).map(\.title)
}

@Test(arguments: [
    ("week", ["Go to Week", "Open the weekly review"]),  // a whole word before the start of one
    ("rev", ["Open the weekly review"]),
    ("new", ["New Action", "New Topic"]),  // equals keep their order
    ("ne", ["New Action", "New Topic", "Go to NeuroBits"]),
    ("add", ["New Action", "New Topic"]),
    ("task new", ["New Action"]),  // in any order, from both the title and the other words
    ("NOTES", ["Open the weekly review", "Go to NeuroBits"]),
    ("cafe", ["Go to Café society"]),
    ("ÁCTION", ["New Action"]),
    ("ction", []),  // the middle of a word
    ("week dentist", []),  // every word has to match
    ("", []), ("  ", []), ("…", []),
])
func whatIsTypedFindsCommandsByTheStartOfTheirWords(_ typed: String, _ found: [String]) {
    #expect(find(typed) == found)
}

@Test func firstLettersCountOnlyWhenNoWordMatches() {
    #expect(find("na") == ["New Action"])
    #expect(find("wr") == ["Open the weekly review"])
    #expect(find("n") == ["New Action", "New Topic", "Go to NeuroBits", "Open the weekly review"])
}
