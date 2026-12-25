import AppDriving
import CoreGraphics
import Foundation
import LifeOSDomain

/// The backups in the command palette, against a made-up service. LifeOS Rehearsal is where the real one is tried.
extension Scenario {
    func backups() async throws {
        try await seed(repository, today: today)
        let first = "Finish the pricing page draft, P1, serves Open Fieldnote to customers"
        let enter: CGKeyCode = 36, escape: CGKeyCode = 53, down: CGKeyCode = 125, up: CGKeyCode = 126
        let field = "Command Palette", make = "Back up now", goBack = "Restore a backup…"
        var app = try open()

        func openPalette() throws {
            app.key(35, [.maskCommand, .maskShift])
            try app.wait("the palette to have the keyboard") { try app.isShowing(field) && app.isFocused(field) }
        }
        func type(_ text: String) throws {
            app.typeKeys(text)
            try app.wait("the palette to hold “\(text)”") { try app.text(in: field) == text }
        }
        func closed() throws { try app.wait("the palette to close") { !app.isShowing(field) } }
        func ask() throws {
            try openPalette()
            try type("restore")
            try app.wait("“\(goBack)” to be highlighted") { try app.isSelected(goBack) }
            app.key(enter)
            try app.wait("the palette to ask") { try app.text(in: field) == "" }
        }

        print("a LifeOS without backups")
        try app.see(first)
        try openPalette()
        try type("back up")
        try app.see("Search for “back up”")
        try check(!app.isShowing(make) && !app.isShowing(goBack), "no command for backups")
        app.quit()

        print("backing up")
        // A year of them.
        let older = (0..<365).map { FakeKeeper.backup(today.adding(-1 - $0).iso, "09:12", $0 == 1 ? "before-1.7.0" : "daily") }
        let keeper = FakeKeeper(older)
        try await keeper.start()
        app = try open(backups: keeper.socket)
        try app.see(first)
        try app.press("Knowledge")
        try app.wait("Knowledge to open") { try app.isSelected("Knowledge") }
        try openPalette()
        try type("back up")
        try app.wait("“\(make)” to be highlighted") { try app.isSelected(make) }
        app.key(enter)
        try closed()
        try app.see("Backed up at 15:42")
        try shoot(app, "backup-made")
        try check(await keeper.kept.count == 366, "one more backup")

        try app.press("Focus Zone")
        try app.see(first)
        print("  \(try openingTime(of: app))")

        print("choosing one")
        let looks = await keeper.looks
        try openPalette()
        try type("restore")
        try check(await keeper.looks == looks, "no look at the backups until they are asked for")
        app.key(escape)
        try closed()
        try ask()
        try app.see("Thu 28 Jan, 15:42")
        try app.see("Tue 26 Jan, 09:12")
        try shoot(app, "backup-choose")
        let newest = try app.area(of: "Thu 28 Jan, 15:42")
        app.key(escape)
        app.key(escape)
        try closed()
        try openPalette()
        try type("restore")
        let time = try app.time(until: "Thu 28 Jan, 15:42", isAt: CGPoint(x: newest.midX, y: newest.midY)) { app.key(enter) }
        print("  the list of 366 backups took \(Int(time / .milliseconds(1))) ms")
        app.key(up)
        try app.wait("the oldest to be highlighted, and in sight") {
            try app.isSelected("Wed 28 Jan 2026, 09:12") && app.area(of: "Wed 28 Jan 2026, 09:12").maxY < newest.minY + 370
        }
        try shoot(app, "backup-oldest")
        app.key(escape)
        app.key(escape)
        try closed()
        try ask()
        try app.see("Thu 28 Jan, 15:42")
        app.key(down)
        app.key(down)
        try app.wait("the second row to be highlighted") { try app.isSelected("Wed 27 Jan, 09:12") }
        app.key(enter)
        try closed()
        try await arrived(keeper, ["20270127-091200-daily"])
        try await Task.sleep(for: .milliseconds(500))
        try check(!app.names().contains { $0.hasPrefix("Not restored") }, "nothing to be said after Cancel")
        try ask()
        try type("friday 25 sep")
        try app.wait("one from last September to be highlighted") { try app.isSelected("Fri 25 Sep 2026, 09:12") }
        try check(!app.isShowing("Wed 27 Jan, 09:12"), "only what fits")
        try shoot(app, "backup-typed")
        app.key(escape)
        app.key(escape)
        try closed()

        print("a backup that fails")
        try app.resize(to: CGSize(width: 100, height: 100))
        await keeper.fail("Docker is not running. Start Docker Desktop, wait until its whale in the menu bar stands still, and then try again")
        try openPalette()
        try type("back up")
        app.key(enter)
        try closed()
        let failed = "Not backed up. Docker is not running. Start Docker Desktop, wait until its whale in the menu bar stands still, and then try again."
        try app.see(failed)
        try shoot(app, "backup-failed")
        try check(try app.cutOff().isEmpty, "the whole reason to be there in the smallest window")
        await keeper.fail(nil)

        print("without the server")
        server.stop()
        try app.see("Server unreachable.")
        try openPalette()
        try type("back up")
        app.key(enter)
        try closed()
        try app.see("Backed up at 15:42")
        try server.start()
        try app.gone("Server unreachable.")

        print("the menu bar program quits the app in the middle")
        try app.press("Focus Zone")
        try app.see(first)
        try app.focus("Reflection")
        app.typeKeys("Half a thou")
        try app.wait("the reflection to hold it") { try app.text(in: "Reflection") == "Half a thou" }
        await keeper.hold()
        try ask()
        try app.see("Wed 27 Jan, 09:12")
        app.key(down)
        app.key(enter)
        try closed()
        try await arrived(keeper, ["20270127-091200-daily", "20270128-154200-manual"])
        app.askToQuit()
        try app.waitUntilQuit(seconds: 5)
        print("  ok: the app quit without a question")
        try await stored("what was typed") { try await repository.day(today, in: life()).entry.reflection == "Half a thou" }
        await keeper.stop()

        print("a menu bar program that hangs")
        let silent = try SilentSocket()
        app = try open("light", zoom: 200, backups: silent.file)
        try app.see(first)
        try ask()
        try app.see("LifeOS cannot reach its backups. Its icon has to be in the menu bar.")
        try shoot(app, "backup-unreachable-light")
        app.key(escape)
        try app.see("Go to today")
    }

    private func arrived(_ keeper: FakeKeeper, _ ids: [String]) async throws {
        let deadline = Date().addingTimeInterval(5)
        while await keeper.asked != ids {
            guard Date() < deadline else { throw Failure("the restores \(ids), not \(await keeper.asked)") }
            try await Task.sleep(for: .milliseconds(20))
        }
        print("  ok: asked for \(ids.last ?? "nothing")")
    }
}
