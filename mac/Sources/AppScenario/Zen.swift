import AppDriving
import CoreGraphics
import LifeOSDomain

/// Zen mode: what it hides, that nothing typed is lost with it, and that a day can be lived in it.
extension Scenario {
    func zen() async throws {
        try await seed(repository, today: today)
        var app = try open()
        let enter: CGKeyCode = 36, escape: CGKeyCode = 53, field = "Command Palette"
        let first = "Finish the pricing page draft, P1, serves Open Fieldnote to customers"

        func run(_ text: String) throws {
            app.key(35, [.maskCommand, .maskShift])
            try app.wait("the palette to have the keyboard") { try app.isShowing(field) && app.isFocused(field) }
            app.typeKeys(text)
            try app.wait("the palette to hold “\(text)”") { try app.text(in: field) == text }
            app.key(enter)
            try app.wait("the palette to close") { !app.isShowing(field) }
        }
        func action(_ title: String) async throws -> Action? { try await life().actions.first { $0.title.text == title } }

        print("turning it on while something is typed")
        try app.see(first)
        try app.focus("Reflection")
        app.typeKeys("Slept well.")
        try app.wait("the reflection to hold it") { try app.text(in: "Reflection") == "Slept well." }
        try run("zen")
        for name in ["Focus Zone", "This week", "End of day", "Reflection", "Run a 10K under 60 minutes"] { try app.gone(name) }
        try app.see(first)
        try app.see("Backlog, 2")
        try app.see("Thursday, 28 January")
        try await stored("the reflection") {
            try await repository.day(today, in: life()).entry.reflection == "Slept well."
        }
        try shoot(app, "zen-day")

        print("a day in it")
        app.key(45, .maskCommand)
        try app.wait("New Action to have the keyboard") { try app.isFocused("New Action") }
        app.typeKeys("Book a table")
        app.key(enter)
        try await stored("the Action") { try await action("Book a table") != nil }
        try app.press("Complete Book a table")
        try await stored("it as done") { try await action("Book a table")?.completedOn == today }
        app.key(escape)
        try app.gone("Focus Zone")
        app.key(6, .maskCommand)
        try await stored("it as open again") { try await action("Book a table").map { $0.completedOn == nil } == true }
        try run("week")
        try app.see("25–31 January")
        try check(!app.isShowing("Focus Zone") && !app.isShowing("This week"), "no navigation and no time strip in Week")
        try shoot(app, "zen-week")
        try run("today")
        try app.see(first)
        try run("end of day")
        try app.see("Values save as you go")
        app.key(escape)
        try app.gone("Values save as you go")

        print("leaving it")
        try app.press(first)
        try app.wait("the Action to be selected") { try app.isSelected(first) }
        app.key(escape)
        try app.wait("the selection to go") { try !app.isSelected(first) }
        try check(!app.isShowing("Focus Zone"), "the first Escape to leave only the selection")
        app.key(escape)
        for name in ["Focus Zone", "This week", "End of day"] { try app.see(name) }
        app.quit()

        print("how it looks")
        app = try open("light")
        try app.see(first)
        try app.see("Focus Zone")
        try run("zen")
        try app.gone("Focus Zone")
        try shoot(app, "zen-day-light")
        try run("week")
        try app.see("25–31 January")
        try shoot(app, "zen-week-light")
        try app.resize(to: CGSize(width: 100, height: 100))
        try shoot(app, "zen-week-small")
        try check(try app.cutOff().isEmpty, "nothing to be cut off in Week")
        try run("today")
        try app.press(first)
        app.key(51)
        try app.see("Dropped")
        try shoot(app, "zen-day-small")
        try check(try app.cutOff().isEmpty, "nothing to be cut off in Day")
    }
}
