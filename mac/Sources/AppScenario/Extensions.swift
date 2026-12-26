import AppDriving
import CoreGraphics
import Foundation
import LifeOSDomain

/// Extensions, and the first of them: a hint after a click, and none after a key or a press by VoiceOver.
extension Scenario {
    func extensions() async throws {
        try await seed(repository, today: today)
        let kept = FileManager.default.temporaryDirectory.appending(path: "lifeos-extensions-\(UUID().uuidString).plist")
        defer { try? FileManager.default.removeItem(at: kept) }
        var app = try open(extensions: kept)
        let escape: CGKeyCode = 53
        let first = "Finish the pricing page draft, P1, serves Open Fieldnote to customers"
        func hint(_ text: String) -> String { "Next time: \(text)" }
        /// Long enough for a hint that is not wanted to show.
        func noHint(_ way: String) throws {
            Thread.sleep(forTimeInterval: 0.4)
            try check(!app.names().contains { $0.hasPrefix("Next time") }, "no hint \(way)")
        }
        func isOpen(_ zone: String) throws { try app.wait("\(zone) to open") { try app.isSelected(zone) } }

        print("keys, and VoiceOver")
        try app.see(first)
        app.key(21, .maskCommand)
        try isOpen("Knowledge")
        try noHint("after ⌘4")
        try app.press("Focus Zone")
        try isOpen("Focus Zone")
        try noHint("after a press through Accessibility")
        app.key(45, .maskCommand)
        try app.wait("New Action to have the keyboard") { try app.isFocused("New Action") }
        try noHint("after ⌘N")
        app.key(escape)

        print("clicks")
        try app.click("Knowledge")
        try isOpen("Knowledge")
        try app.see(hint("⌘4 opens Knowledge"))
        try app.click("Search", role: "AXTextField")
        try app.wait("Search to have the keyboard") { try app.isFocused("Search") }
        try app.see(hint("⌘F searches"))
        try app.click("Focus Zone")
        try app.see(hint("⌘1 opens Focus Zone"))
        try app.see(first)
        try app.click("New Action", role: "AXTextField")
        try app.see(hint("⌘N starts a new Action"))
        try shoot(app, "hint")
        app.key(escape)
        try app.click("Complete Fix the sign-up email")
        try app.see(hint("Space completes the selected Action"))
        try await stored("it as done") { try await life().actions.first { $0.title.text == "Fix the sign-up email" }?.completedOn == today }
        try app.gone(hint("Space completes the selected Action"))
        try app.click("Complete Order running socks")
        try await stored("another as done") { try await life().actions.first { $0.title.text == "Order running socks" }?.completedOn == today }
        try noHint("for the same keys a moment later")

        print("dropping with the mouse")
        try app.press(first)
        try app.click("More for Finish the pricing page draft")
        try app.see(hint("Return opens the menu of the selected Action"))
        try app.wait("Drop to be in sight") { try app.isInSight("Drop") }
        try app.click("Drop")
        try app.see(hint("Delete drops the selected Action"))
        try app.see("Undo")
        let shown = try app.area(of: hint("Delete drops the selected Action"), role: "AXStaticText")
        try check(!shown.isNull && !shown.insetBy(dx: -14, dy: -8).intersects(try app.area(of: "Undo")), "the hint to be clear of Undo")
        try shoot(app, "hint-and-undo")

        print("the switch")
        app.key(35, [.maskCommand, .maskShift])
        try app.wait("the palette to have the keyboard") { try app.isShowing("Command Palette") && app.isFocused("Command Palette") }
        app.typeKeys("extens")
        try app.wait("Extensions to be highlighted") { try app.isSelected("Extensions…") }
        app.key(36)
        try app.see("Extensions")
        try app.see("Says which keys do the same, after you use the mouse or the command palette.")
        try check(try app.isSelected("Shortcut hints On"), "the hints to be on at first")
        try app.press("Shortcut hints Off")
        try app.wait("the switch to be off") { try app.isSelected("Shortcut hints Off") }
        try shoot(app, "extensions")
        app.key(escape)
        try app.gone("Extensions")
        // The form takes clicks until it has faded out.
        try await Task.sleep(for: .milliseconds(300))
        try app.click("Cycles")
        try isOpen("Cycles")
        try noHint("while it is off")
        app.quit()
        app = try open("light", extensions: kept)
        try app.see("Focus Zone")
        try app.click("Knowledge")
        try isOpen("Knowledge")
        try noHint("after a restart")
    }
}
