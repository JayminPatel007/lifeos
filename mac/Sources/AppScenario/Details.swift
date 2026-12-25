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
        app.key(53)

        print("whom an Action is about, and the interaction once it is done")
        let ask = "Ask about the pricing page", priya = "Priya Nair"
        func talked() async throws -> [String] {
            let known = try await repository.knowledge()
            return known.people.first { $0.name == priya }.map { known.interactions(with: $0.id).map(\.note) } ?? []
        }
        try app.press("Knowledge")
        try app.press("People")
        try app.press("Person \(priya)")
        try app.press("Add an Action about \(priya)")
        try app.wait("the cursor in New Action") { try app.isFocused("New Action") }
        try app.see("Leave out \(priya)")
        try app.type(ask, into: "New Action")
        try shoot(app, "details-new-about")
        app.key(36)
        try app.press("\(ask), P2, about \(priya)")
        try app.press("More for \(ask)")
        try app.press("Person of \(ask)")
        try app.press("No Person")
        try await stored("nobody") { try await action(ask).map { $0.person == nil } == true }
        try shoot(app, "details-person-menu")
        app.key(53)
        app.key(z, .maskCommand)
        try app.press("Open \(priya)")
        try app.see("Complete \(ask)")
        try shoot(app, "details-person-page")
        try app.press("Day")
        try app.press("Complete \(ask)")
        try app.see("Log interaction")
        try shoot(app, "details-log-interaction")
        try app.press("Log interaction")
        try app.press("Add interaction")
        try await stored("the interaction") { try await talked().contains(ask) }
        try app.press("Day")

        print("an overdue Action that waits for someone else")
        let reply = "Reply to Anika about the contract"
        try app.press("\(reply), P1, serves Open Fieldnote to customers")
        try app.press("More for \(reply)")
        try app.press("Person of \(reply)")
        try app.press("Anika Rao")
        try await stored("Anika") { try await action(reply)?.person != nil }
        try app.press("More for \(reply)")
        try app.press("Mark waiting on Anika Rao")
        try app.see("Waiting, 1")
        try app.see("\(reply), P1, serves Open Fieldnote to customers, about Anika Rao, waiting since 28 Jan")
        try await stored("that it waits since today") { try await action(reply)?.waitingSince == today }
        try shoot(app, "details-waiting")
        app.key(z, .maskCommand)
        try app.gone("Waiting, 1")
        try await stored("that it waits no more") { try await action(reply)?.waitingSince == nil }

        print("what waits, in Week")
        let build = "Send the beta invites", anika = try await action(reply)!.person
        for title in [call, build] { try await repository.wait(action(title)!.id, since: today.adding(-8)) }
        try await repository.setPerson(anika, of: action(build)!.id)
        try app.press("Week")
        try app.see("\(call), waiting since 20 Jan, planned for Thursday, 28 January")
        try app.see("\(build), waiting on Anika Rao since 20 Jan, planned for Friday, 29 January")
        try app.see("Dentist at 16:30, planned for Thursday, 28 January")
        try shoot(app, "details-waiting-week")
        try await repository.wait(action(call)!.id, since: nil)
        try app.press("Day")

        print("a deadline")
        let passport = "Check passport expiry", due = "Deadline of \(passport)"
        try app.press("\(passport), Reminder")
        try app.press("More for \(passport)")
        try app.enter("31 Feb", into: due)
        try app.see("February has no 31st.")
        try app.type("4 Feb", into: due)
        try app.see("Thursday, 4 February. Press Return to save.")
        app.key(36)
        try await stored("the deadline") { try await action(passport)?.deadline == Day(iso: "2027-02-04") }
        try app.see("Saved")
        try app.enter("9:30", into: "Time of \(passport)")
        try await stored("the time beside it") { try await action(passport)?.time?.text == "09:30" }
        try app.enter("8 Feb", into: "Move to date")
        try await stored("a Do Date after the deadline") { try await action(passport)?.doDate == Day(iso: "2027-02-08") }
        app.key(z, .maskCommand)
        try app.see("\(passport), at 09:30, Reminder, Due 4 Feb")
        try app.press("More for \(passport)")
        try shoot(app, "details-deadline-menu")
        app.key(53)
        try shoot(app, "details-deadline")

        print("reminders")
        try app.press("More for \(passport)")
        let offer = "Remind me at the time of each Action"
        try check(!app.isShowing(offer), "no reminders from a build from source")
        app.key(53)
        let file = FileManager.default.temporaryDirectory.appending(path: "lifeos-reminders-\(UUID().uuidString).txt")
        defer { try? FileManager.default.removeItem(at: file) }
        func given() -> String { (try? String(contentsOf: file, encoding: .utf8)) ?? "" }
        let reminding = try open(reminders: file)
        try reminding.press("\(passport), at 09:30, Reminder, Due 4 Feb")
        try reminding.press("More for \(passport)")
        try reminding.see(offer)
        try shoot(reminding, "details-reminders-offer")
        try check(given().isEmpty, "nothing to be scheduled before that is chosen")
        try reminding.press(offer)
        try reminding.see("Reminders are on")
        try check(given().contains("2027-01-28 09:30 \(passport)\n"), "a reminder at the time of the Action")
        try reminding.enter("10:15", into: "Time of \(passport)")
        try await stored("another time") { try await action(passport)?.time?.text == "10:15" }
        try reminding.see("Saved")
        try check(given().contains("10:15 \(passport)") && !given().contains("09:30"), "the reminder to follow its Action")
        reminding.quit()

        print("a title of 140 characters")
        let long = "Call Mum about the March visit, ask which week suits her, whether the spare key is still with the neighbour, and how her knee is after the fall"
        try app.press(noted)
        try app.press("More for \(call)")
        try app.enter(long, into: "Title of \(call)")
        try await stored("the long title") { try await action(long) != nil }
        try shoot(app, "details-long-title")
        try check(try app.height(of: "Title of \(long)") > 45, "all of the title to show in the menu")
        app.key(53)
    }
}
