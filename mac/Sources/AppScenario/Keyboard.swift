import AppDriving
import CoreGraphics
import LifeOSDomain

/// Uses the app from the keyboard: the cursor is where typing is expected, and
/// Tab and Return reach what they should.
extension Scenario {
    func keyboard() async throws {
        try await seed(repository, today: today)
        let app = try open()
        let tab: CGKeyCode = 48, enter: CGKeyCode = 36, down: CGKeyCode = 125, escape: CGKeyCode = 53
        let area = "AXTextArea", actions = "Actions"
        let first = "Finish the pricing page draft, P1, serves Open Fieldnote to customers"

        func reaches(_ name: String, _ way: String, role: String = "AXTextField") throws {
            try app.wait("“\(name)” to have the keyboard \(way)") { try app.isFocused(name, role: role) }
            print("  ok: “\(name)” has the keyboard \(way)")
        }
        func reachesList(_ way: String) throws { try reaches(actions, way, role: "AXGroup") }
        func selects(_ name: String) throws { try app.wait("“\(name)” to be selected") { try app.isSelected(name) } }
        /// Types like a person who does not look first.
        func typeBlind(_ text: String, into name: String, _ way: String, role: String = "AXTextField") throws {
            try reaches(name, way, role: role)
            app.typeKeys(text)
            try app.wait("“\(name)” to hold “\(text)”") { try app.text(in: name, role: role) == text }
        }
        func action(_ title: String) async throws -> Action? { try await life().actions.first { $0.title.text == title } }

        print("New Action, from another screen")
        try app.see(first)
        app.key(19, .maskCommand)
        try app.see("Purpose")
        app.key(45, .maskCommand)
        try typeBlind("Book a table", into: "New Action", "on ⌘N in the Alignment Zone")
        try shoot(app, "keyboard-new-action")
        app.key(enter)
        try await stored("the Action") { try await action("Book a table")?.doDate == today }
        try app.press("Alignment Zone")
        try app.press("Health that lasts, 2 to fix")
        try app.press("Add an Action to Pick a race and register")
        try typeBlind("Compare three races", into: "New Action", "on Add one")
        app.key(enter)
        try await stored("the Project’s Action") { try await action("Compare three races")?.link != Action.Link.none }

        print("Tab on Day, in reading order")
        app.key(escape)
        app.key(down)
        try selects(first)
        try reachesList("on Down")
        app.key(tab)
        try reaches("Sleep", "on Tab from the selected Action")
        app.key(tab)
        app.key(tab)
        try reaches("Reflection", "two fields on")
        for _ in 1...3 { app.key(tab, .maskShift) }
        try reachesList("on Shift-Tab")
        app.key(tab, .maskShift)
        try reaches("New Action", "on Shift-Tab from the list")

        print("the Action menu")
        app.key(tab)
        try reachesList("on Tab from New Action")
        app.key(enter)
        try reaches("Move to date", "on Return")
        try shoot(app, "keyboard-menu")
        app.typeKeys("tomorrow")
        app.key(tab)
        try reaches("Time of Finish the pricing page draft", "on Tab")
        app.key(tab)
        try reaches("Deadline of Finish the pricing page draft", "on Tab again")
        app.key(tab)
        try reaches("Title of Finish the pricing page draft", "on Tab from the last field, and not one behind the menu")
        app.key(tab)
        try reaches("Note of Finish the pricing page draft", "on Tab from the title", role: "AXTextArea")
        app.key(tab)
        try reaches("Move to date", "on Tab again")
        try check(try await action("Finish the pricing page draft")?.doDate == today, "only Return to move the Action")
        app.key(escape)
        try app.gone("Move to")
        try reachesList("again after Escape")

        print("an Action left over from another day")
        let late = "Renew car insurance, Urgent"
        for _ in 1...11 { app.key(down) }
        try selects(late)
        app.key(enter)
        try typeBlind("today", into: "Move to date", "on Return")
        app.key(enter)
        try await stored("it as due today") { try await action("Renew car insurance")?.doDate == today }
        try app.gone("Move to")
        try selects(late)
        app.key(enter)
        try typeBlind("tomorrow", into: "Move to date", "on Return")
        app.key(enter)
        try await stored("it as due tomorrow") { try await action("Renew car insurance")?.doDate == today.adding(1) }
        try selects("Dentist at 16:30, Scheduled")
        try reachesList("with the next Action selected")
        app.key(49)
        try await stored("what Space completed") { try await action("Dentist at 16:30")?.completedOn == today }

        print("a menu that takes no keyboard")
        app.key(45, .maskCommand)
        try typeBlind("Buy", into: "New Action", "on ⌘N in Day")
        try app.press("Priority")
        try app.press("Urgent")
        try app.gone("P4")
        app.typeKeys(" milk")
        try app.wait("the title to go on") { try app.text(in: "New Action") == "Buy milk" }
        app.key(enter)
        try await stored("it as urgent") { try await action("Buy milk")?.priority == .urgent }

        print("End of day")
        try app.press("End of day")
        try typeBlind("Slept well.", into: "Long reflection", "on opening the panel", role: area)
        app.key(tab)
        try app.wait("Tab to leave the text") { try !app.isFocused("Long reflection", role: area) }
        try check(try app.text(in: "Long reflection", role: area) == "Slept well.", "no tab in the text")
        app.key(escape)
        try app.gone("Long reflection")
        try app.see("Reflection")
        app.key(down)
        try reachesList("on Down after the panel")
        try app.focus("Reflection")
        app.typeKeys("Slept well and ran.")
        try app.wait("the footer to hold it") { try app.text(in: "Reflection") == "Slept well and ran." }
        app.key(35, [.maskCommand, .maskShift])
        try typeBlind("end of day", into: "Command Palette", "on ⇧⌘P")
        app.key(enter)
        try reaches("Long reflection", "on opening the panel from the footer", role: area)
        try check(try app.text(in: "Long reflection", role: area) == "Slept well and ran.", "what was typed in the footer to be there")
        app.key(escape)
        try app.gone("Long reflection")

        print("forms")
        try app.press("Alignment Zone")
        try app.press("A home people visit, 1 to fix")
        try app.press("Add a Goal")
        try typeBlind("Eight chairs", into: "Title", "in New Goal")
        try shoot(app, "keyboard-form")
        app.key(tab)
        try typeBlind("1 May", into: "Target", "on Tab")
        app.key(enter)
        try await stored("the Goal") { try await life().alignment.goals.contains { $0.title == "Eight chairs" } }
        try app.gone("New Goal")
        try app.press("Overview")
        try app.press("Edit Purpose and Pillars")
        try reaches("Purpose", "in Purpose and Pillars", role: area)
        app.key(tab)
        try reaches("Pillar 1", "on Tab")
        try app.press("Add Pillar")
        try typeBlind("Play", into: "Pillar 5", "on Add Pillar")
        app.key(enter)
        try app.gone("Pillar 5")
        try await stored("the Pillar") { try await repository.pillars().pillars.last == "Play" }
        try app.press("Knowledge")
        try app.press("NeuroBits")
        try app.press("New NeuroBit")
        try typeBlind("Bread at home", into: "Title", "in New NeuroBit")
        app.key(enter)
        try await stored("the NeuroBit") {
            try await repository.knowledge().neuroBits.contains { $0.title == "Bread at home" }
        }
        try app.gone("Create")
        try app.press("Week")
        try app.press("Open review")
        try typeBlind("Mornings work.", into: "Weekly notes", "on Open review", role: area)
    }
}
