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

        print("media that moves on, with none pressed")
        try app.press("NeuroBits")
        try app.press("Start Index funds, explained")
        try app.see("Complete Index funds, explained")
    }
}
