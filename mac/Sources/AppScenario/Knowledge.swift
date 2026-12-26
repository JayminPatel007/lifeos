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

        func bit(_ title: String) async throws -> NeuroBit? { try await known().neuroBits.first { $0.title == title } }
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

        print("a Note, and the Action it is for")
        let pricing = "What good pricing pages share", page = "Write the pricing page"
        func action(_ title: String) async throws -> Action? { try await life().actions.first { $0.title.text == title } }
        try app.press("NeuroBits")
        try app.press(pricing)
        try app.press("Add an Action for \(pricing)")
        try app.wait("the name of the Note in New Action") { try app.text(in: "New Action") == pricing }
        try app.wait("the cursor in New Action") { try app.isFocused("New Action") }
        try app.type(page, into: "New Action")
        try shoot(app, "knowledge-new-action")
        app.key(36)
        try app.see("Open \(pricing)")
        try check(!app.isShowing("Leave out \(pricing)"), "New Action to be empty again")
        try await stored("the Action with its Note") {
            let (made, note) = (try await action(page), try await bit(pricing))
            return made?.neuroBit != nil && made?.neuroBit == note?.id && made?.doDate == today
        }
        try app.press("\(page), P2")
        try shoot(app, "knowledge-action-row")
        app.key(6, .maskCommand)
        try app.see("Restore \(page)")
        try await stored("it dropped by ⌘Z, with its Note") {
            let gone = try await action(page)
            return gone?.isDropped == true && gone?.neuroBit != nil
        }
        try app.press("Restore \(page)")
        try app.see("Complete \(page)")
        try app.press("Open \(pricing)")
        try app.see("Complete \(page)")
        try check(try app.isSelected(pricing), "the Note to open")
        try shoot(app, "knowledge-used-in")

        print("another NeuroBit for an Action that is there")
        try app.press("Day")
        try app.press("\(page), P2")
        try app.press("More for \(page)")
        try app.press("NeuroBit of \(page)")
        try app.press("Obviously Awesome")
        try await stored("the other one") { try await action(page)?.neuroBit == bit("Obviously Awesome")?.id }
        try shoot(app, "knowledge-action-menu")
        app.key(53)
        try app.gone("Move to")
        app.key(6, .maskCommand)
        try await stored("the Note again after ⌘Z") { try await action(page)?.neuroBit == bit(pricing)?.id }

        print("a book, and who recommended it")
        try app.press("Knowledge")
        try app.press("NeuroBits")
        try app.press("Obviously Awesome")
        try app.press("Show Notes")
        try app.gone("Add an Action for Obviously Awesome")
        try await stored("the first Note in the panel") {
            let first = try await repository.knowledge().neuroBits(in: .notes).first
            return try app.isSelected(first?.title ?? "")
        }
        try shoot(app, "knowledge-notes")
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
        try check(app.isSelected("Working in Public"), "the new Media to be listed, though only Notes were")
        try shoot(app, "knowledge-media-text")
        try await stored("why it is on the list") {
            try await bit("Working in Public")?.body == "Priya, for the community page."
        }
        try app.press("Edit NeuroBit")
        try app.type("Priya and Omar.", into: "Text", role: "AXTextArea")
        try app.press("Save")
        try await stored("the changed text") { try await bit("Working in Public")?.body == "Priya and Omar." }

        print("something half remembered")
        let search = "Search"
        try app.press("Day")
        app.key(3, .maskCommand)
        try app.wait("the cursor in the search field") { try app.isFocused(search) }
        try app.type("costs film", into: search)
        try app.see("Lena Fischer, Interaction, 28 Jan")
        try check(!app.isShowing("Priya Nair, Interaction, 28 Jan"), "every word to be needed")
        try app.type("priya", into: search)
        try app.see("Priya Nair, Person")
        try app.see("Write to Priya about the beta, Action, done 5 Jan")
        try app.see("Working in Public, Media")
        try shoot(app, "knowledge-search")
        try app.type("pricing", into: search)
        try app.see("\(pricing), Note")
        app.key(36)
        try app.see("Add an Action for \(pricing)")
        try check(try app.text(in: search) == "", "the search to end when something opens")
        try app.type("swimming pool", into: search)
        try app.see("Nothing has all of these words.")
        app.key(53)
        try app.see("Add an Action for \(pricing)")
        try app.type("lab leith", into: search)
        try app.press("Lena Fischer, Interaction, 28 Jan")
        try check(try app.isSelected(lena), "an interaction to open its Person")
        try await alignment(app, search)
        try await actions(app, search)
    }

    /// Finds what is in the Alignment Zone by its name, whatever became of it, and goes to it.
    private func alignment(_ app: AppDriver, _ search: String) async throws {
        print("a Goal, a Project, and a Life Aspiration by name")
        func look(for words: String) throws {
            app.key(3, .maskCommand)
            try app.wait("the cursor in the search field") { try app.isFocused(search) }
            try app.type(words, into: search)
        }
        try look(for: "bedroom")
        try app.press("Darken the bedroom, Project, on hold")
        try app.see("Project, On hold, target 14 Feb")
        try app.see("Goal Sleep 7.5 hours on average, Active")
        try look(for: "home people")
        try app.press("A home people visit, Life Aspiration")
        try app.see("No Goal serves this yet")

        let home = try await life().alignment.aspirations.first { $0.title == "A home people visit" }!
        for number in 10...30 {
            let goal = Goal(
                id: RecordID(), aspiration: home.id, title: "A party \(number)", target: today.adding(number), status: .notStarted,
                createdOn: today)
            try await repository.create(goal)
            if number == 30 { try await repository.set(Goal.Status.active, of: goal.id) }
        }
        try look(for: "party")
        try app.see("A party 30, Goal, active")
        try shoot(app, "knowledge-search-goal")
        try look(for: "party 29")
        try app.see("Found, 1")
        app.key(36)
        try app.see("Goal, Not started, target 26 Feb")
        try app.wait("the Goal to scroll into sight") { try app.isInSight("Goal A party 29, Not started") }
        try shoot(app, "knowledge-search-goal-open")
        for _ in 0..<20 { app.key(126) }
        try app.see("Goal, Active, target 27 Feb")
        try app.wait("the arrow keys to scroll up to the first Goal") { try app.isInSight("Goal A party 30, Active") }
    }

    /// Finds Actions by a word, whatever became of them, and goes to the day of each.
    private func actions(_ app: AppDriver, _ search: String) async throws {
        print("an Action by a word of it")
        func find(_ word: String, _ name: String, _ row: String) throws {
            app.key(3, .maskCommand)
            try app.wait("the cursor in the search field") { try app.isFocused(search) }
            try app.type(word, into: search)
            try app.press(name)
            try app.wait("\(row) to be selected") { try app.isInSight(row) && app.isSelected(row) }
        }
        let beta = "serves Open Fieldnote to customers", dentist = try await life().actions.first { $0.title.text == "Dentist at 16:30" }!
        try await repository.setNote("Ask what a crown costs.\nBring the insurance card.", of: dentist.id)
        try await repository.wait(dentist.id, since: today)
        try find("invites", "Send the beta invites, Action, 29 Jan", "Send the beta invites, P2, \(beta)")
        try app.see("Friday, 29 January")
        try find("renew", "Renew car insurance, Action, 26 Jan", "Renew car insurance, Urgent")
        try app.see("Thursday, 28 January")
        try find("insurance card", "Dentist at 16:30, Action, waiting since 28 Jan", "Dentist at 16:30, Scheduled, waiting since 28 Jan, has a note")
        try find("crash", "Fix the crash on old iPhones, Action, done 6 Jan", "Fix the crash on old iPhones, P3, \(beta)")
        try app.see("Wednesday, 6 January")
        try shoot(app, "knowledge-search-action")
        try await privateTexts(app, search)
    }

    /// Finds a reflection, the notes of a week, and an annual review, and opens each where it was written.
    private func privateTexts(_ app: AppDriver, _ search: String) async throws {
        print("a reflection and the reviews by a word of them")
        let lonely = "I have not had friends over once.", lesson = "Every plan to see friends was the first thing to go."
        try await repository.save(DailyEntry(date: today.adding(-11), reflection: lonely))
        try await repository.save(WeeklyReview(week: today.monday.adding(-28), notes: "Called two friends."))
        try await repository.save(AnnualReview(year: 2026, lessons: lesson))
        func look() throws {
            app.key(3, .maskCommand)
            try app.wait("the cursor in the search field") { try app.isFocused(search) }
            try app.type("friends", into: search)
        }
        try look()
        try app.see("Reflection, 17 Jan")
        try shoot(app, "knowledge-search-private")
        try app.press("Reflection, 17 Jan")
        try app.wait("the whole reflection") { try app.text(in: "Long reflection", role: "AXTextArea") == lonely }
        try app.see("Sunday, 17 January")
        try look()
        try app.press("Weekly review, Week of 28 Dec")
        try app.wait("the notes of the week") { try app.text(in: "Weekly notes", role: "AXTextArea") == "Called two friends." }
        try shoot(app, "knowledge-search-week")
        try look()
        try app.press("Annual review, 2026")
        try app.see(lesson)
    }
}
