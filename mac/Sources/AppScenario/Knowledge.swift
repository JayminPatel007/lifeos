import AppDriving
import LifeOSDomain

/// Writes down what a person reads, thinks and hears, links it to what it is for, and finds it again.
extension Scenario {
    func knowledge() async throws {
        try await seed(repository, today: today)
        let app = try open()
        let talked = "What you talked about", lena = "Person Lena Fischer"
        func known() async throws -> KnowledgeData { try await repository.knowledge() }
        func interactions(_ name: String) async throws -> [Interaction] {
            let data = try await known()
            return data.people.first { $0.name == name }.map { data.interactions(with: $0.id) } ?? []
        }

        func topics(of ids: [RecordID<Topic>]?) async throws -> [String] {
            try await life().topics.filter { ids?.contains($0.id) == true }.map(\.title).sorted()
        }

        print("two interactions in a row, with nobody pressed")
        try app.press("Knowledge")
        try app.press("People")
        try check(try app.isSelected(lena), "the one not spoken to for the longest to show")
        try app.enter("She found a lab for the film.", into: talked)
        try await stored("the first") { try await interactions("Lena Fischer").count == 1 }
        try app.see("Interaction 28 Jan")
        try check(try app.isSelected(lena), "Lena to stay open, although others are now quiet for longer")
        try app.enter("The lab is in Leith.", into: talked)
        try await stored("both on Lena") { try await interactions("Lena Fischer").count == 2 }

        print("a long interaction")
        let long =
            "She knows the lab in Leith that still does colour film, will ask what a roll costs now, and wants to see the kitchen when it is done."
        try app.type(long, into: talked)
        try shoot(app, "knowledge-long-interaction")
        app.key(36)
        try await stored("all of it") { try await interactions("Lena Fischer").contains { $0.note == long } }
        try app.press("Interaction 28 Jan")
        try app.see("Edited note")
        try shoot(app, "knowledge-edit-interaction")
        try app.press("Cancel")

        print("an interaction about a Topic that its Person does not have")
        let priced = "People ask what it costs before they ask what it does."
        try app.press("Person Priya Nair")
        try app.type(priced, into: talked)
        try app.press("Writing")
        try app.press("Money")
        try shoot(app, "knowledge-interaction-topics")
        try app.press("Add interaction")
        try app.gone("Add interaction")
        func talk() async throws -> Interaction? { try await interactions("Priya Nair").first { $0.note == priced } }
        try await stored("both Topics with it") { try await topics(of: talk()?.topics) == ["Money", "Writing"] }
        try app.press("Interaction 28 Jan")
        try app.press("Money")
        try app.press("Product")
        try app.press("Save interaction")
        try await stored("the changed Topics") { try await topics(of: talk()?.topics) == ["Product", "Writing"] }
        try app.press("Topics")
        try shoot(app, "knowledge-topics-counts")
        try app.press("Topic Writing, feeds Open Fieldnote to customers")
        try app.see(priced)
        try shoot(app, "knowledge-topic-interactions")
        try app.press(priced)
        try check(try app.isSelected("Person Priya Nair"), "the interaction to open its Person")

        print("media that moves on, with none pressed")
        try app.press("NeuroBits")
        try app.press("Start Index funds, explained")
        try app.see("Complete Index funds, explained")

        print("a book, and who recommended it")
        func bit(_ title: String) async throws -> NeuroBit? { try await known().neuroBits.first { $0.title == title } }
        try app.press("New NeuroBit")
        try shoot(app, "knowledge-new-media")
        try app.press("Kind Note")
        try shoot(app, "knowledge-new-note")
        try app.press("Kind Document")
        try app.press("Kind Media")
        try app.type("Working in Public", into: "Title")
        try app.type("Priya, for the community page.", into: "Text", role: "AXTextArea")
        try app.press("Create")
        try app.see("Priya, for the community page.")
        try shoot(app, "knowledge-media-text")
        try await stored("why it is on the list") {
            try await bit("Working in Public")?.body == "Priya, for the community page."
        }
        try app.press("Edit NeuroBit")
        try app.type("Priya and Omar.", into: "Text", role: "AXTextArea")
        try app.press("Save")
        try await stored("the changed text") { try await bit("Working in Public")?.body == "Priya and Omar." }
    }
}
