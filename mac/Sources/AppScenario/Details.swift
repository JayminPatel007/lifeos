import AppDriving
import ApplicationServices
import LifeOSDomain

/// What an Action holds beside its plan, in its menu, on its row, and after each thing that can happen to it.
extension Scenario {
    func details() async throws {
        try await seed(repository, today: today)
        let app = try open()
        let z: CGKeyCode = 6
        func action(_ title: String) async throws -> Action? { try await life().actions.first { $0.title.text == title } }

        print("a note")
        let call = "Call Mum about the March visit", noted = "\(call), P2, has a note"
        let note = "- which week suits her\n- the spare key\n- her knee"
        try app.press("\(call), P2")
        try app.press("More for \(call)")
        try app.type(note, into: "Note of \(call)", role: kAXTextAreaRole)
        try shoot(app, "details-menu")
        app.key(53)
        try await stored("the note on closing the menu") { try await action(call)?.note == note }
        try app.see(noted)
        try shoot(app, "details-row")
        app.key(z, .maskCommand)
        try await stored("no note on ⌘Z") { try await action(call)?.note == "" }
        try app.press("More for \(call)")
        try app.type(note, into: "Note of \(call)", role: kAXTextAreaRole)
        try app.press("Tomorrow")
        try await stored("the note before the move") { try await action(call).map { $0.note == note && $0.doDate == today.adding(1) } == true }
        app.key(z, .maskCommand)
        try app.press("Note of \(call)")
        try app.see("Move to")
        try check(try app.text(in: "Note of \(call)", role: kAXTextAreaRole) == note, "the mark to open the menu with the note")

        print("a title of 140 characters")
        let long = "Call Mum about the March visit, ask which week suits her, whether the spare key is still with the neighbour, and how her knee is after the fall"
        try app.enter(long, into: "Title of \(call)")
        try await stored("the long title") { try await action(long) != nil }
        try shoot(app, "details-long-title")
        try check(try app.height(of: "Title of \(long)") > 45, "all of the title to show in the menu")
        app.key(53)
    }
}
