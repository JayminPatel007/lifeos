import AppDriving
import CoreGraphics
import LifeOSDomain

/// The commands of the palette that ask for one more thing, all from the keyboard.
extension Scenario {
    func paletteQuestions() async throws {
        try await seed(repository, today: today)
        let app = try open()
        let field = "Command Palette", enter: CGKeyCode = 36, escape: CGKeyCode = 53
        let socks = "Order running socks, Quick"

        func type(_ text: String) throws {
            app.typeKeys(text)
            try app.wait("the palette to hold “\(text)”") { try app.text(in: field) == text }
        }
        /// Runs the command that asks, which leaves the field empty for the answer.
        func ask(_ text: String, _ command: String) throws {
            app.key(35, [.maskCommand, .maskShift])
            try app.wait("the palette to have the keyboard") { try app.isShowing(field) && app.isFocused(field) }
            try type(text)
            try app.wait("“\(command)” to be highlighted") { try app.isSelected(command) }
            app.key(enter)
            try app.wait("the field to be empty, with the keyboard") { try app.text(in: field) == "" && app.isFocused(field) }
        }
        func answer(_ text: String, _ row: String) throws {
            try type(text)
            try app.wait("“\(row)” to be highlighted") { try app.isSelected(row) }
            app.key(enter)
            try closed()
        }
        func closed() throws { try app.wait("the palette to close") { !app.isShowing(field) } }
        func action() async throws -> Action? { try await life().actions.first { $0.title.text == "Order running socks" } }

        print("a date")
        try app.press(socks)
        try app.wait("it to be selected") { try app.isSelected(socks) }
        let before = try await life().actions
        try ask("date", "Go to a date…")
        app.key(escape)
        try app.see("Mark waiting")
        app.key(escape)
        try closed()
        try ask("postpone date", "Move to a date…")
        try type("someday")
        app.key(enter)
        try app.see("Not a date. Try 1 May.")
        try shoot(app, "palette-not-a-date")
        app.key(escape)
        app.key(escape)
        try closed()
        try check(try await life().actions == before, "Escape to change nothing")
        try ask("postpone date", "Move to a date…")
        try type("friday")
        try app.wait("the day to be highlighted") { try app.isSelected("Friday, 29 January") }
        try shoot(app, "palette-date")
        app.key(enter)
        try closed()
        try await stored("it as due on Friday") { try await action()?.doDate == today.adding(1) }
        app.key(6, .maskCommand)
        try await stored("it as due today again") { try await action()?.doDate == today }
        try app.wait("it to be selected again") { try app.isSelected(socks) }
        try ask("urgent", "Set priority…")
        try answer("p1", "P1")
        try await stored("it as P1") { try await action()?.priority == .p1 }
        let project = try await life().alignment.projectGroups().last!
        func isLinked() async throws -> Bool { try await action()?.link == .project(project.projects[0].id) }
        try ask("set project", "Set project…")
        try app.wait("the Goal beside its Project") { try app.value(of: project.projects[0].title) == project.goal.title }
        try shoot(app, "palette-projects")
        try answer(project.projects[0].title, project.projects[0].title)
        try await stored("it in the Project") { try await isLinked() }
        try ask("set project", "Set project…")
        // New Action has a "No project" of its own, so the row cannot be looked up by its name.
        try type("no pro")
        app.key(enter)
        try closed()
        try await stored("it without a Project") { try await action()?.link == Action.Link.none }
        app.key(6, .maskCommand)
        try await stored("it in the Project again") { try await isLinked() }
        try ask("overdue", "Move all in the Backlog…")
        try answer("tomorrow", "Friday, 29 January")
        try app.see("Moved 2 to tomorrow")
        app.key(6, .maskCommand)
        try await stored("both as overdue again") { try await life().actions.filter { $0.isOpen && $0.doDate < today && !$0.isWaiting }.count == 2 }

        print("what End of day says is still open")
        let open = try await life().stillOpen(after: today).count, planned = try await life().plannedCount(on: today.adding(1))
        try app.press("End of day")
        try app.see("\(open) still open")
        try ask("move all", "Move all still open…")
        try type("tomorrow")
        try app.wait("how full tomorrow is") {
            try app.value(of: "Friday, 29 January") == "\(open) still open, \(planned) planned"
        }
        try shoot(app, "palette-still-open")
        app.key(enter)
        try closed()
        try app.see("Moved \(open) to tomorrow")
        try await stored("nothing as left open") { try await life().stillOpen(after: today).isEmpty }
        try app.wait("the reflection to have the keyboard again") { try app.isFocused("Long reflection", role: "AXTextArea") }
        app.key(6, .maskCommand)
        try app.see("\(open) still open")
        app.key(escape)
        try app.gone("Long reflection")

        try ask("calendar", "Go to a date…")
        try answer("18 July", "Saturday, 18 July 2026")
        try app.see("Saturday, 18 July 2026")

        print("a new Project")
        try ask("new proj", "New Project…")
        try shoot(app, "palette-goals")
        try answer("10K", "Run a 10K under 60 minutes")
        try app.wait("New Project to have the keyboard") { try app.isFocused("Title") }
        app.typeKeys("Find a running club")
        app.key(48)
        app.typeKeys("1 May")
        app.key(enter)
        try await stored("the Project under its Goal") {
            let alignment = try await life().alignment, project = alignment.projects.first { $0.title == "Find a running club" }
            return alignment.goals.first { $0.id == project?.goal }?.title == "Run a 10K under 60 minutes"
        }
        try app.gone("Create")

        print("an interaction")
        guard let person = try await life().people.last else { throw Failure("there is nobody in the life") }
        try ask("log an", "Log an interaction…")
        try answer(person.name, person.name)
        try app.wait("the note to have the keyboard") { try app.isFocused("What you talked about") }
        app.typeKeys("Her new job")
        app.key(enter)
        try await stored("the interaction") {
            try await repository.knowledge().interactions(with: person.id).contains { $0.note == "Her new job" && $0.on == today }
        }
    }
}
