import AppDriving
import CoreGraphics
import LifeOSDomain

/// The command palette from the keyboard: it opens over everything, runs commands, and gives the keyboard back as it was.
extension Scenario {
    func palette() async throws {
        try await seed(repository, today: today)
        try await repository.create(Action(title: try Title("Call the dentist"), doDate: today.adding(5), priority: .p2))
        var app = try open()
        let enter: CGKeyCode = 36, escape: CGKeyCode = 53, down: CGKeyCode = 125, up: CGKeyCode = 126, left: CGKeyCode = 123
        let field = "Command Palette", area = "AXTextArea"
        let first = "Finish the pricing page draft, P1, serves Open Fieldnote to customers"

        func openPalette() throws {
            app.key(35, [.maskCommand, .maskShift])
            try app.wait("the palette to have the keyboard") { try app.isShowing(field) && app.isFocused(field) }
        }
        func type(_ text: String) throws {
            app.typeKeys(text)
            try app.wait("the palette to hold “\(text)”") { try app.text(in: field) == text }
        }
        func closed() throws { try app.wait("the palette to close") { !app.isShowing(field) } }
        func run(_ text: String) throws {
            try openPalette()
            try type(text)
            app.key(enter)
            try closed()
        }
        func holds(_ text: String, _ name: String, role: String = "AXTextField") throws {
            try app.wait("“\(name)” to hold “\(text)”") { try app.text(in: name, role: role) == text }
            print("  ok: “\(name)” holds “\(text)”")
        }

        print("from all four zones")
        try app.see(first)
        for zone in ["Focus Zone", "Alignment Zone", "Cycles", "Knowledge"] {
            try app.press(zone)
            try app.wait("\(zone) to open") { try app.isSelected(zone) }
            try run("week")
            try app.see("25–31 January")
            print("  ok: “week” and Return open Week from \(zone)")
        }

        print("the keyboard goes back")
        app.key(45, .maskCommand)
        try app.wait("New Action to have the keyboard") { try app.isFocused("New Action") }
        app.typeKeys("Buy")
        try holds("Buy", "New Action")
        try openPalette()
        try type("we")
        app.key(escape)
        try closed()
        app.typeKeys(" milk")
        try holds("Buy milk", "New Action")
        for _ in 1...5 { app.key(left) }
        try openPalette()
        app.key(escape)
        try closed()
        app.typeKeys("er")
        try holds("Buyer milk", "New Action")
        // A person who does not wait for the palette. No letter may land in the field behind it.
        app.key(35, [.maskCommand, .maskShift])
        app.typeKeys("today")
        try holds("today", field)
        app.key(35, [.maskCommand, .maskShift])
        try closed()
        try holds("Buyer milk", "New Action")
        try app.type("", into: "New Action")
        app.key(escape)
        try app.press("End of day")
        try app.wait("the reflection to have the keyboard") { try app.isFocused("Long reflection", role: area) }
        app.typeKeys("Slept")
        try holds("Slept", "Long reflection", role: area)
        try openPalette()
        try shoot(app, "palette-end-of-day")
        app.key(escape)
        try closed()
        app.typeKeys(" well.")
        try holds("Slept well.", "Long reflection", role: area)
        app.key(escape)
        try app.gone("Long reflection")

        print("Return with nothing typed")
        try app.press(first)
        try app.wait("the Action to be selected") { try app.isSelected(first) }
        let before = try await life().actions
        try openPalette()
        try shoot(app, "palette")
        app.key(enter)
        app.key(49)
        try holds(" ", field)
        try check(try await life().actions == before, "no Action to change on the server")
        app.key(escape)
        try closed()
        try app.wait("the list to have the keyboard") { try app.isFocused("Actions", role: "AXGroup") }
        app.key(down)
        try app.wait("Down to move the selection") { try !app.isSelected(first) }

        print("a form")
        try run("new topic")
        try app.wait("New Topic to have the keyboard") { try app.isFocused("Title") }
        app.typeKeys("Bread")
        try holds("Bread", "Title")
        app.key(35, [.maskCommand, .maskShift])
        try app.see("Discard what you typed?")
        try check(!app.isShowing(field), "the form to stay in front")
        try holds("Bread", "Title")
        try app.press("Discard")
        try app.gone("Discard what you typed?")

        print("search")
        try openPalette()
        try type("dentist")
        try app.wait("the Action of today to be highlighted") { try app.isSelected("Dentist at 16:30") }
        for _ in 1...2 { app.key(down) }
        try app.wait("the search to be highlighted") { try app.isSelected("Search for “dentist”") }
        app.key(enter)
        try closed()
        try app.see("Call the dentist, Action, 2 Feb")
        try holds("dentist", "Search")

        print("how fast it opens")
        try app.press("Focus Zone")
        try app.see(first)
        print("  \(try openingTime(of: app))")

        print("how it looks")
        try openPalette()
        let whole = try app.area(of: "Go to today")
        app.key(up)
        try app.wait("the last command to be highlighted, and in sight") {
            try app.isSelected("Extensions…") && app.area(of: "Extensions…").maxY < whole.minY + 400
        }
        try type("new")
        try check(try app.area(of: "New Action").minY < whole.minY, "the best match to be at the top")
        try shoot(app, "palette-typed")
        app.key(escape)
        app.quit()
        app = try open("light")
        try app.see(first)
        try openPalette()
        try shoot(app, "palette-light")
        app.quit()
        app = try open("light", zoom: 200)
        try app.see(first)
        try app.resize(to: CGSize(width: 100, height: 100))
        try openPalette()
        try shoot(app, "palette-zoom")
        try check(try app.cutOff().isEmpty, "nothing to be cut off with every command")
        try type("ne")
        try shoot(app, "palette-zoom-typed")
        try check(try app.cutOff().isEmpty, "nothing to be cut off with a few")
    }

    /// From ⇧⌘P until the first command is there, 20 times. To compare two builds, run both on the same Mac.
    func openingTime(of app: AppDriver) throws -> String {
        let first = "Open End of day", field = "Command Palette"
        func close() throws {
            app.key(53)
            try app.wait("the palette to close") { !app.isShowing(field) }
        }
        app.key(35, [.maskCommand, .maskShift])
        let row = try app.area(of: first)
        try close()
        let times = try (0..<20).map { _ in
            let time = try app.time(until: first, isAt: CGPoint(x: row.midX, y: row.midY)) { app.key(35, [.maskCommand, .maskShift]) }
            try close()
            return time / .milliseconds(1)
        }.sorted()
        func ms(_ time: Double) -> String { "\(Int(time.rounded())) ms" }
        return "the palette opened in \(ms((times[9] + times[10]) / 2)), the median of 20. The slowest took \(ms(times[19]))"
    }
}
