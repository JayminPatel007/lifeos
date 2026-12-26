import AppDriving
import CoreGraphics
import LifeOSDomain

/// Changes the selected Actions with the command palette, and takes each change back with ⌘Z.
extension Scenario {
    func paletteActions() async throws {
        try await seed(repository, today: today)
        let app = try open()
        let field = "Command Palette", tomorrow = today.adding(1)
        let socks = "Order running socks, Quick"

        func openPalette(typing text: String) throws {
            app.key(35, [.maskCommand, .maskShift])
            try app.wait("the palette to have the keyboard") { try app.isShowing(field) && app.isFocused(field) }
            app.typeKeys(text)
            try app.wait("the palette to hold “\(text)”") { try app.text(in: field) == text }
        }
        func run(_ text: String, _ command: String) throws {
            try openPalette(typing: text)
            try app.wait("“\(command)” to be highlighted") { try app.isSelected(command) }
            app.key(36)
            try app.wait("the palette to close") { !app.isShowing(field) }
        }
        func action(_ title: String) async throws -> Action? { try await life().actions.first { $0.title.text == title } }
        func isStarred() async throws -> Bool {
            guard let action = try await action("Order running socks") else { return false }
            return try await repository.day(today, in: life()).entry.isStarred(action.id)
        }
        func undo(_ what: String, _ isBack: () async throws -> Bool) async throws {
            app.key(6, .maskCommand)
            try await stored(what, isBack)
        }

        print("one Action")
        try app.press("Star Morning run")
        try app.press(socks)
        try app.wait("it to be selected") { try app.isSelected(socks) }
        app.key(35, [.maskCommand, .maskShift])
        try app.see("Mark waiting")
        try shoot(app, "palette-action")
        app.key(53)
        try app.gone("Mark waiting")
        let planned = "\(try await life().plannedCount(on: tomorrow)) planned"
        try openPalette(typing: "tom")
        try app.wait("how full tomorrow is") { try app.value(of: "Move to tomorrow") == "Order running socks, \(planned)" }
        try shoot(app, "palette-action-typed")
        app.key(53)
        try app.wait("the palette to close") { !app.isShowing(field) }

        try run("done", "Complete")
        try await stored("it as done") { try await action("Order running socks")?.completedOn == today }
        try await undo("it as open again") { try await action("Order running socks").map { $0.completedOn == nil } == true }
        try run("tom", "Move to tomorrow")
        try app.see("Moved to tomorrow")
        try await stored("it as due tomorrow") { try await action("Order running socks")?.doDate == tomorrow }
        try await undo("it as due today") { try await action("Order running socks")?.doDate == today }
        try app.wait("it to be selected again") { try app.isSelected(socks) }
        try run("star", "Star")
        try await stored("its star") { try await isStarred() }
        try await undo("it without a star") { try await !isStarred() }
        try run("delete", "Drop")
        try app.see("Dropped")
        try await stored("it as dropped") { try await action("Order running socks")?.isDropped == true }
        try await undo("it as open") { try await action("Order running socks")?.isOpen == true }
        try app.wait("it to be selected again") { try app.isSelected(socks) }
        try run("rename", "Open the menu")
        try app.wait("the menu to have the keyboard") { try app.isFocused("Move to date") }
        app.key(53)

        print("what Return on “today” does")
        try app.press("Renew car insurance, Urgent")
        try run("today", "Go to today")
        try check(try await action("Renew car insurance")?.doDate != today, "nothing to have moved")

        print("three at once")
        try app.press(socks)
        try app.wait("it to be selected") { try app.isSelected(socks) }
        for _ in 1...2 { app.key(126, .maskShift) }
        try app.see("3 selected")
        let before = try await life().actions.filter { $0.doDate == tomorrow && !$0.isExpected }.count
        func moved() async throws -> Int { try await life().actions.filter { $0.doDate == tomorrow && !$0.isExpected }.count - before }
        try openPalette(typing: "tom")
        try app.wait("how full tomorrow is") { try app.value(of: "Move to tomorrow") == "3 selected, \(planned)" }
        try shoot(app, "palette-several")
        app.key(36)
        try app.see("Moved 3 to tomorrow")
        try await stored("three as due tomorrow") { try await moved() == 3 }
        try await undo("all three as due today") { try await moved() == 0 }
        try app.see("3 selected")

        print("a Goal and an Action by their names")
        let savings = "Six months of savings"
        func goalStatus() async throws -> Goal.Status? { try await life().alignment.goals.first { $0.title == savings }?.status }
        try openPalette(typing: "savings")
        try app.wait("the Goal to be highlighted") { try app.isSelected(savings) }
        try check(try app.value(of: savings) == "Money without worry, Goal, active", "the row to say what it is")
        try shoot(app, "palette-goal-found")
        app.key(36)
        try app.see("Goal \(savings), Active")
        try check(try await goalStatus() == .active, "going there to change nothing")
        app.key(35, [.maskCommand, .maskShift])
        try app.wait("the palette to have the keyboard") { try app.isShowing(field) && app.isFocused(field) }
        try shoot(app, "palette-goal")
        app.typeKeys("drop")
        try app.wait("the palette to hold “drop”") { try app.text(in: field) == "drop" }
        app.key(36)
        try await stored("the Goal as dropped") { try await goalStatus() == .dropped }
        try await undo("the Goal as active") { try await goalStatus() == .active }
        try run("passport", "Check passport expiry")
        try app.wait("the Action to be selected in Day") { try app.isSelected("Check passport expiry, Reminder") }
        try run("done", "Complete")
        try await stored("it as done") { try await action("Check passport expiry")?.completedOn == today }
    }
}
