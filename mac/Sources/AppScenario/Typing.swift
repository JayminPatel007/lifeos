import AppDriving
import LifeOSDomain

/// Types on every screen that keeps text, leaves in every way there is, and
/// checks that nothing is lost.
extension Scenario {
    func typing() async throws {
        try await seed(repository, today: today)
        var app = try open()
        func day() async throws -> DaySnapshot { try await repository.day(today, in: life()) }
        func reflection(_ text: String, _ way: String) async throws {
            try await stored("the reflection \(way)") { try await day().entry.reflection == text }
        }

        print("the reflection")
        try app.type("Slow start.", into: "Reflection")
        try app.see("Not saved yet")
        try app.press("Day before")
        try await reflection("Slow start.", "on going to another day")
        try app.press("Back to today")
        try app.wait("the reflection to be back") { try app.text(in: "Reflection") == "Slow start." }
        try app.enter("Slow start, good finish.", into: "Reflection")
        try app.see("Saved")
        try shoot(app, "reflection-saved")
        try check(try !app.isFocused("Reflection"), "Return to leave the field")
        try await reflection("Slow start, good finish.", "on Return")
        try app.gone("Saved")
        try app.type("Good finish.", into: "Reflection")
        try app.focus("New Action")
        try await reflection("Good finish.", "on leaving the field")

        print("End of day")
        try app.press("End of day")
        try app.type("Ran in the rain.\nSlept well.", into: "Long reflection", role: "AXTextArea")
        try shoot(app, "end-of-day-typing")
        try app.press("Save reflection")
        try app.gone("Long reflection")
        try app.see("Saved")
        try await reflection("Ran in the rain.\nSlept well.", "on Save reflection")
        try app.press("End of day")
        try app.type("Ran in the rain.", into: "Long reflection", role: "AXTextArea")
        app.key(53)
        try app.gone("Long reflection")
        try await reflection("Ran in the rain.", "on Escape")

        print("a Tracker number")
        func sleep() async throws -> TrackedValue? {
            let day = try await day()
            return day.life.trackers.first { $0.name == "Sleep" }.flatMap { day.values[$0.id] }
        }
        try app.type("6.5", into: "Sleep")
        try app.press("Week")
        try await stored("the number on leaving the screen") { try await sleep() == .number("6.5") }
        try app.press("Day")
        try app.type("7:15", into: "Sleep")
        try app.press("Week")
        try app.press("Day")
        try app.see("Not a number")
        try check(try app.text(in: "Sleep") == "7:15", "a number that cannot be saved to stay")
        try app.enter("7.2", into: "Sleep")
        try await stored("the corrected number") { try await sleep() == .number("7.2") }

        print("reviews")
        func notes() async throws -> String { try await repository.week(today.monday, in: life()).review.notes }
        try app.press("Week")
        try app.press("Notes")
        try app.type("Mornings work.", into: "Weekly notes", role: "AXTextArea")
        try app.press("Next week")
        try await stored("the notes on going to another week") { try await notes() == "Mornings work." }
        try app.press("Previous week")
        try app.press("Notes")
        try app.wait("the notes to be back") { try app.text(in: "Weekly notes", role: "AXTextArea") == "Mornings work." }
        try app.press("Close weekly review")
        func annual() async throws -> AnnualReview { try await repository.year(2027, in: life()).review }
        try app.press("Year")
        try app.press("Open annual review")
        try app.type("The kitchen is done.", into: "Highlights", role: "AXTextArea")
        try app.type("Rest is work too.", into: "Lessons", role: "AXTextArea")
        try app.focus("Highlights", role: "AXTextArea")
        try app.see("Saved")
        // The keyboard has to be there first, or leaving Highlights saves this text too.
        try app.focus("Lessons", role: "AXTextArea")
        try app.gone("Saved")
        try app.type("Rest is work.", into: "Lessons", role: "AXTextArea")
        try app.see("Not saved yet")
        try shoot(app, "annual-typing")
        try app.press("Show 2028")
        try await stored("both texts on going to another year") {
            let review = try await annual()
            return review.highlights == "The kitchen is done." && review.lessons == "Rest is work."
        }
        try app.press("Show 2027")
        try app.wait("the text to be back") { try app.text(in: "Lessons", role: "AXTextArea") == "Rest is work." }

        print("a form")
        let question = "Discard what you typed?"
        try app.press("Alignment Zone")
        try app.press("A home people visit, 1 to fix")
        try app.press("Add a Goal")
        try app.see("New Goal")
        app.key(53)
        try app.gone("New Goal")
        try app.press("Add a Goal")
        try app.type("Host Mum in May", into: "Title")
        app.key(53)
        try app.see(question)
        try shoot(app, "form-discard")
        app.key(53)
        try app.gone(question)
        app.key(18, .maskCommand)
        try app.see(question)
        try app.press("Keep editing")
        try app.gone(question)
        try check(try app.text(in: "Title") == "Host Mum in May", "the title to be kept")
        app.key(53)
        try app.see(question)
        app.key(2, .maskCommand)
        try app.gone("New Goal")
        try app.press("Add a Goal")
        try check(try app.text(in: "Title") == "", "a discarded title to be gone")
        try app.press("Cancel")
        try app.press("Knowledge")
        try app.enter("Gardening", into: "New Topic")
        try app.see("Create")
        app.key(53)
        try app.see(question)
        try app.press("Discard")
        try app.gone(question)

        print("fields with their own button")
        try app.type("Pottery", into: "New Topic")
        try app.press("People")
        try app.press("Person Lena Fischer")
        try app.type("Lent me the wide lens.", into: "What you talked about")
        try app.press("Topics")
        try app.wait("the new Topic to be kept") { try app.text(in: "New Topic") == "Pottery" }
        try app.type("", into: "New Topic")
        try app.press("People")
        try app.press("Person Lena Fischer")
        try app.wait("the interaction to be kept") {
            try app.text(in: "What you talked about") == "Lent me the wide lens."
        }
        try app.enter("Lent me the wide lens.", into: "What you talked about")
        try app.see("Interaction 28 Jan")

        print("someone else changes the same day")
        try app.press("Focus Zone")
        try app.type("Mine.", into: "Reflection")
        var other = try await day().entry
        other.reflect("Theirs.")
        try await repository.save(other)
        try app.focus("New Action")
        try app.see("Someone else changed this day, so the change was not saved.")
        try check(try app.text(in: "Reflection") == "Mine.", "what was typed to stay")
        try app.press("Reload")
        try app.wait("their reflection") { try app.text(in: "Reflection") == "Theirs." }

        print("the server goes away while typing")
        try app.type("Written offline.", into: "Reflection")
        server.stop()
        try app.press("Week")
        try app.see("Server unreachable.")
        try server.start()
        try await reflection("Written offline.", "when it was back")

        print("quitting")
        try app.press("Day")
        try app.type("Typed, then quit.", into: "Reflection")
        app.key(12, .maskCommand)
        try app.waitUntilQuit()
        try await reflection("Typed, then quit.", "on quitting")
        app = try open()
        try app.type("Typed, then closed.", into: "Reflection")
        try app.closeWindow()
        try app.waitUntilQuit()
        try await reflection("Typed, then closed.", "on closing the window")
        app = try open()
        try app.type("Buy milk", into: "New Action")
        app.key(12, .maskCommand)
        try app.see("Some text is not saved")
        try app.press("Go back")
        try app.gone("Some text is not saved")
        try check(try app.text(in: "New Action") == "Buy milk", "the app to go on")
        app.key(12, .maskCommand)
        try app.press("Quit without saving")
        try app.waitUntilQuit()
        print("  ok: the app quit without it")
    }
}
