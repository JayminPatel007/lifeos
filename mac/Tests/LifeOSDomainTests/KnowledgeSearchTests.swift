import LifeOSDomain
import Testing

private let day = Day(iso: "2027-01-28")!
private let priya = Person(name: "Priya Nair", note: "Runs a field team"), rene = Person(name: "René", note: "")
private let topics = [Topic(title: "Pricing", details: "What it costs"), Topic(title: "Running")]
private let knowledge = KnowledgeData(
    neuroBits: [
        NeuroBit(title: "Obviously Awesome", kind: .media(.plan, rating: nil), body: "Priya told me about it, for the pricing page."),
        NeuroBit(title: "What good pricing pages share", kind: .note, body: "One price\nin large type."),
        NeuroBit(title: "Race calendar", kind: .document, url: "https://worldathletics.org"),
    ],
    people: [priya, rene],
    interactions: [
        Interaction(person: priya.id, on: day.adding(-9), note: "Pricing first"),
        Interaction(person: priya.id, on: day, note: "Asked about the pricing"),
        Interaction(person: rene.id, on: day, note: ""),
    ])
private func found(_ query: String) -> [String] {
    KnowledgeSearch(query, topics: topics, in: knowledge).hits.map(\.title)
}

@Test func titlesComeBeforeTextsAndEachKindInItsOrder() {
    #expect(found("pricing") == ["Pricing", "What good pricing pages share", "Obviously Awesome", "Priya Nair", "Priya Nair"])
    let talks = KnowledgeSearch("pricing", topics: [], in: knowledge).hits.suffix(2).map(\.excerpt)
    #expect(talks == ["Asked about the pricing", "Pricing first"], "newest first")
}

@Test(arguments: [
    ("page priya", ["Obviously Awesome"]), ("PRIYA", ["Priya Nair", "Obviously Awesome"]),
    ("priya asked", ["Priya Nair"]), ("rene", ["René"]), ("athletics", ["Race calendar"]),
    ("large pricing", ["What good pricing pages share"]), ("swimming", []), ("pricing swimming", []), ("  ", []),
])
func everyWordHasToBeThere(query: String, titles: [String]) { #expect(found(query) == titles) }

@Test func anExcerptIsOneLineFromJustBeforeWhatWasFound() {
    func excerpt(_ body: String, _ query: String) -> String? {
        let data = KnowledgeData(neuroBits: [NeuroBit(title: "Knee", kind: .note, body: body)], people: [], interactions: [])
        return KnowledgeSearch(query, topics: [], in: data).hits.first?.excerpt
    }
    let long = "It starts two days after a hill session, never after a long flat run. Shoes made no difference."
    #expect(excerpt(long, "shoes") == "…session, never after a long flat run. Shoes made no difference.")
    #expect(excerpt(long, "starts") == long)
    #expect(excerpt("First line\nand the second", "knee") == "First line and the second")
    #expect(excerpt("", "knee") == "")
}
