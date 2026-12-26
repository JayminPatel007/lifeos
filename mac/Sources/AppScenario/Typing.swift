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
        let warning = "Not saved yet"
        try app.type("Slow start.", into: "Reflection")
        try shoot(app, "reflection-typing")
        try check(!app.isShowing(warning), "no warning about text that saves by itself")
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
        try check(!app.isShowing(warning), "no warning in the panel")
        for old in ["Close", "Save reflection"] { try check(!app.isShowing(old), "no “\(old)” beside Done") }
        try app.press("Done")
        try app.gone("Long reflection")
        try app.see("Saved")
        try await reflection("Ran in the rain.\nSlept well.", "on Done")
        try app.gone("Saved")
        try app.press("End of day")
        try app.type("Ran in the rain.\nSlept badly.", into: "Long reflection", role: "AXTextArea")
        try check(try app.isFocused("Long reflection", role: "AXTextArea"), "the cursor in the text")
        app.key(1, .maskCommand)
        try app.see("Saved")
        try shoot(app, "end-of-day-saved")
        try await reflection("Ran in the rain.\nSlept badly.", "on ⌘S")
        try check(try app.isFocused("Long reflection", role: "AXTextArea"), "the panel to stay, with the cursor in the text")
        try app.type("Ran in the rain.\nSlept fine.", into: "Long reflection", role: "AXTextArea")
        app.key(36, .maskCommand)
        try app.gone("Long reflection")
        try await reflection("Ran in the rain.\nSlept fine.", "on ⌘Return, with no line added")
        try app.press("End of day")
        try app.type("Ran in the rain.", into: "Long reflection", role: "AXTextArea")
        app.key(53)
        try app.gone("Long reflection")
        try await reflection("Ran in the rain.", "on Escape")

        print("from the footer into End of day, and back")
        try app.type("Ran in the r", into: "Reflection")
        try app.press("End of day")
        try app.wait("the panel to have the reflection") { try app.text(in: "Long reflection", role: "AXTextArea") == "Ran in the r" }
        try await reflection("Ran in the r", "on opening the panel")
        try app.press("Done")
        try app.wait("the footer to have it again") { try app.text(in: "Reflection") == "Ran in the r" }
        try app.type("7:1", into: "Sleep")
        try check(!app.isShowing("Not a number"), "nothing to be said about half a number")
        try app.press("End of day")
        try app.see("Edit Trackers")
        try app.see("Not a number")
        try check(try app.text(in: "Sleep") == "7:1", "half a number to go along")
        try shoot(app, "end-of-day-half-a-number")
        try app.press("Done")
        try app.gone("Edit Trackers")
        try app.see("Not a number")
        try check(try app.text(in: "Sleep") == "7:1", "half a number to come back")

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
        let usual = "Usually about 6.8 h"
        try check(!app.isShowing(usual), "nothing to be said about an ordinary number")
        try app.enter("75", into: "Sleep")
        try app.see(usual)
        try shoot(app, "number-unusual")
        try await stored("the unusual number too") { try await sleep() == .number("75") }
        try app.press("End of day")
        try app.see("Edit Trackers")
        try shoot(app, "number-unusual-panel")
        try app.press("Done")
        try app.type("7.2", into: "Sleep")
        try app.gone(usual)
        app.key(36)
        try await stored("the corrected number") { try await sleep() == .number("7.2") }
        try check(!app.isShowing(usual), "nothing to be said about the corrected number")

        print("New Action")
        let sentence = "Ask Sam which campsite they went to, and whether it has hot water"
        try app.type(sentence, into: "New Action")
        try shoot(app, "new-action-long")
        // It is about 420 points long.
        try check(try app.width(of: "New Action") > 430, "room for the whole sentence")
        let tooLong = "Title is longer than 200 characters"
        try app.enter(String(repeating: "Post the parcel. ", count: 20), into: "New Action")
        try app.see(tooLong)
        try shoot(app, "new-action-error")
        try app.type(String(repeating: "Post the parcel. ", count: 19), into: "New Action")
        try check(app.isShowing(tooLong), "the error to stay while the title is too long")
        try app.type("Post the parcel to Omar", into: "New Action")
        try app.gone(tooLong)
        app.key(36)
        try await stored("the Action") { try await life().actions.contains { $0.title.text == "Post the parcel to Omar" } }

        print("a day and a time in the title of New Action")
        try app.type("Book the hall friday 3pm", into: "New Action")
        try app.see("Fri 29 Jan, 15:00, keep it in the title")
        try shoot(app, "new-action-when")
        app.key(36)
        try app.see("Added to tomorrow")
        try await stored("the day and the time") {
            try await life().actions.contains {
                $0.title.text == "Book the hall" && $0.doDate == today.adding(1) && $0.time?.text == "15:00"
            }
        }
        try app.type("Watch the one from friday 8pm", into: "New Action")
        try check(!app.isShowing("Fri 29 Jan, 20:00, keep it in the title"), "a day that belongs to the title to stay in it")
        try app.type("Hear the talk monday", into: "New Action")
        try app.press("Mon 1 Feb, keep it in the title")
        try app.gone("Mon 1 Feb, keep it in the title")
        try app.enter("Hear the talk monday", into: "New Action")
        try await stored("the title with its words") {
            try await life().actions.contains { $0.title.text == "Hear the talk monday" && $0.doDate == today }
        }

        print("a deadline in the title of New Action")
        func added(_ title: String) async throws -> Action? { try await life().actions.first { $0.title.text == title } }
        try app.type("File the tax return by 31 jan", into: "New Action")
        try app.see("by Sun 31 Jan, keep it in the title")
        try shoot(app, "new-action-deadline")
        app.key(36)
        try await stored("the deadline, for today") {
            try await added("File the tax return").map { $0.doDate == today && $0.deadline == today.adding(3) } == true
        }
        try app.see("File the tax return, P2, Due 31 Jan")
        try app.type("Call Sam friday 3pm by 31 jan", into: "New Action")
        try app.see("Fri 29 Jan, 15:00, by Sun 31 Jan, keep it in the title")
        try shoot(app, "new-action-day-and-deadline")
        app.key(36)
        try await stored("the day beside the deadline") {
            try await added("Call Sam").map { $0.doDate == today.adding(1) && $0.deadline == today.adding(3) } == true
        }
        try app.type("Drop by friday", into: "New Action")
        try app.press("by Fri 29 Jan, keep it in the title")
        try app.gone("by Fri 29 Jan, keep it in the title")
        try app.enter("Drop by friday", into: "New Action")
        try await stored("the title with its words") {
            try await added("Drop by friday").map { $0.doDate == today && $0.deadline == nil } == true
        }

        print("a title of New Action that repeats")
        func routine(_ title: String) async throws -> Routine? { try await life().alignment.routines.first { $0.title == title } }
        let make = "Make it a Routine", plants = "Feed the ferns every sunday"
        try app.type("Feed the ferns every 2 weeks", into: "New Action")
        try check(!app.isShowing(make), "no Routine to be offered for days that it cannot have")
        try app.type(plants, into: "New Action")
        try app.see(make)
        try shoot(app, "new-action-repeats")
        try app.press(make)
        try app.see("New Routine")
        try app.wait("the title to be filled in") { try app.text(in: "Title") == "Feed the ferns" }
        try check(try app.isSelected("Sunday") && !app.isSelected("Monday"), "Sunday and no other day to be chosen")
        try app.see("No Goal")
        try shoot(app, "new-action-routine")
        try app.press("Cancel")
        try app.gone("New Routine")
        try check(try app.text(in: "New Action") == plants, "the text to stay after Cancel")
        try app.press(make)
        try app.press("Create")
        try app.see("Routine added, Sun")
        try await stored("the Routine") {
            try await routine("Feed the ferns").map { $0.goal == nil && $0.days == .weekly(Weekdays(iso: [7])) } == true
        }
        try app.wait("New Action to be empty, with the cursor") { try app.text(in: "New Action") == "" && app.isFocused("New Action") }
        try shoot(app, "new-action-routine-added")
        try app.type("Pay rent every month on the 28th", into: "New Action")
        try app.press(make)
        try app.see("It comes on your list by itself: every month on day 28.")
        try app.press("Create")
        try app.see("Pay rent, P2")
        try app.enter("Pay rent every 1st", into: "New Action")
        try await stored("a plain Action on Return") { try await added("Pay rent every 1st")?.doDate == today }
        try app.type("Stretch every day 7 am", into: "New Action")
        try app.see(make)
        try app.see("07:00, keep it in the title")
        try shoot(app, "new-action-repeats-at-a-time")
        try app.enter("Stretch every day 7 am", into: "New Action")
        try await stored("the time of a plain Action") { try await added("Stretch every day")?.time?.text == "07:00" }

        print("the Action menu")
        func action(_ title: String) async throws -> Action? { try await life().actions.first { $0.title.text == title } }
        let call = "Call Mum about the March visit", callDad = "Call Dad about the March visit"
        try app.press("\(call), P2")
        try app.press("More for \(call)")
        try app.type(callDad, into: "Title of \(call)")
        try app.type("3:30 pm", into: "Time of \(call)")
        try app.press("Tomorrow")
        try app.see("Moved to tomorrow")
        try await stored("the title, the time, and the day") {
            let action = try await action(callDad)
            return action?.time?.text == "15:30" && action?.doDate == today.adding(1)
        }
        try app.press("Undo")
        try await stored("it as due today again, with its new title") { try await action(callDad)?.doDate == today }
        try app.see("\(callDad), at 15:30, P2")
        try shoot(app, "action-menu-saved")
        try app.press("More for \(callDad)")
        try app.type(call, into: "Title of \(callDad)")
        try app.press("Cooking")
        try await stored("the title with a Topic") { try await action(call)?.topics.count == 2 }
        try app.type("", into: "Time of \(call)")
        app.key(53)
        try app.gone("Move to")
        try await stored("no time on Escape") { try await action(call).map { $0.time == nil } == true }
        try app.press("More for \(call)")
        try app.type("half three", into: "Time of \(call)")
        app.key(53)
        try app.gone("Move to")
        try app.press("More for \(call)")
        try app.see("Such as 15:30 or 3:30 pm.")
        try check(try app.text(in: "Time of \(call)") == "half three", "a time that cannot be saved to stay")
        try shoot(app, "action-menu-kept")
        try app.type("", into: "Time of \(call)")
        app.key(53)
        try app.gone("Move to")

        print("an error from the server goes with its text")
        try app.press("End of day")
        try app.press("Edit Trackers")
        try app.type("Water", into: "Tracker name")
        try app.enter("glasses of water", into: "Unit")
        let longUnit = "A unit is at most 12 characters"
        try app.see(longUnit)
        try app.focus("Tracker name")
        try check(app.isShowing(longUnit), "the error to stay while the text is the same")
        try app.type("glasses", into: "Unit")
        try app.gone(longUnit)
        try app.type("", into: "Unit")
        try app.type("", into: "Tracker name")
        try app.press("Knowledge")
        try app.press("People")
        try app.enter("Anika Rao", into: "New person")
        let longName = "A name is longer than 80 characters"
        try app.enter(String(repeating: "Anika ", count: 20), into: "Name")
        try app.see(longName)
        try app.type("Anika", into: "Name")
        try app.gone(longName)
        try app.enter(String(repeating: "Anika ", count: 20), into: "Name")
        try app.see(longName)
        try app.press("Cancel")
        try app.gone("Cancel")
        try check(!app.isShowing(longName), "the error of a closed form to be gone")
        try app.press("Topics")

        print("reviews")
        func notes() async throws -> String { try await repository.week(today.monday, in: life()).review.notes }
        try app.press("Week")
        try app.press("Open review")
        try app.type("Mornings work.", into: "Weekly notes", role: "AXTextArea")
        try app.press("Next week")
        try await stored("the notes on going to another week") { try await notes() == "Mornings work." }
        try app.press("Previous week")
        try app.press("Open review")
        try app.wait("the notes to be back") { try app.text(in: "Weekly notes", role: "AXTextArea") == "Mornings work." }
        try app.press("Close weekly review")
        func annual() async throws -> AnnualReview { try await repository.year(2027, in: life()).review }
        try app.press("Year")
        try app.press("Open annual review")
        try app.type(String(repeating: "The kitchen. ", count: 1_000), into: "Highlights", role: "AXTextArea")
        try app.focus("Lessons", role: "AXTextArea")
        let longText = "The text is longer than 10000 characters"
        try app.see(longText)
        try app.see(warning)
        try shoot(app, "annual-refused")
        // Leaving Lessons tries to save again. That has to end first, or it clears the error too.
        try app.focus("Highlights", role: "AXTextArea")
        try await Task.sleep(for: .milliseconds(500))
        try app.see(longText)
        try app.type("The kitchen is done.", into: "Highlights", role: "AXTextArea")
        try app.gone(longText)
        try app.type("Rest is work too.", into: "Lessons", role: "AXTextArea")
        try app.focus("Highlights", role: "AXTextArea")
        try app.see("Saved")
        // The keyboard has to be there first, or leaving Highlights saves this text too.
        try app.focus("Lessons", role: "AXTextArea")
        try app.gone("Saved")
        try app.type("Rest is work.", into: "Lessons", role: "AXTextArea")
        try shoot(app, "annual-typing")
        try check(!app.isShowing(warning), "no warning about a review that saves by itself")
        try check(try await annual().lessons == "Rest is work too.", "it to be only typed so far")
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
        try app.type("1 March 2025", into: "Target")
        try app.see("Saturday, 1 March 2025. That is in the past.")
        try check(try app.isEnabled("Create"), "a past target to be allowed")
        try shoot(app, "goal-past-target")
        try app.type("30 feb", into: "Target")
        try app.see("February has no 30th.")
        try check(try !app.isEnabled("Create"), "a day that does not exist not to be allowed")
        try shoot(app, "goal-no-such-day")
        try app.type("1 May", into: "Target")
        try app.see("Saturday, 1 May")
        try newTopic(app)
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
        try app.see(warning)
        try shoot(app, "reflection-refused")
        try app.press("Reload")
        try app.wait("their reflection") { try app.text(in: "Reflection") == "Theirs." }

        print("another client adds an Action while the app is in the background")
        try app.press("Post the parcel to Omar, P2")
        try app.type("Half a thou", into: "Reflection")
        try await repository.create(Action(title: Title("Water the basil"), doDate: today, priority: .p2))
        // Longer than the app takes to ask whether the server is there.
        try await Task.sleep(for: .milliseconds(1_500))
        try check(!app.isShowing("Water the basil, P2"), "the open app not to have it yet")
        try app.activate()
        try app.see("Water the basil, P2")
        try check(try app.text(in: "Reflection") == "Half a thou", "the half-typed reflection to stay")
        try check(try await day().entry.reflection == "Theirs.", "it to be only typed so far")
        try check(try app.isSelected("Post the parcel to Omar, P2"), "the selected Action to stay selected")
        try shoot(app, "added-elsewhere")

        print("the server goes away while typing")
        try app.type("Written offline.", into: "Reflection")
        server.stop()
        try app.press("Week")
        try app.see("Server unreachable.")
        try server.start()
        try await reflection("Written offline.", "when it was back")
        try app.press("Day")
        try app.press("End of day")
        try app.type("Closed offline.", into: "Long reflection", role: "AXTextArea")
        server.stop()
        try app.see(warning)
        try app.see("Server unreachable.")
        try check(try app.isEnabled("End of day"), "the title to close the panel without the server too")
        try shoot(app, "end-of-day-offline")
        app.key(36, .maskCommand)
        try app.gone("Long reflection")
        try shoot(app, "reflection-offline")
        try check(app.isShowing(warning), "the warning to stay after the panel")
        try check(try app.text(in: "Reflection") == "Closed offline.", "the text to stay")
        try server.start()
        try await reflection("Closed offline.", "when it was back again")
        try app.gone(warning)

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
        try app.press("\(call), P2")
        try app.press("More for \(call)")
        try app.type(callDad, into: "Title of \(call)")
        app.key(12, .maskCommand)
        try app.waitUntilQuit()
        try await stored("the title on quitting") { try await action(callDad) != nil }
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

    /// A Topic that is missing, made in the form that needs it.
    private func newTopic(_ app: AppDriver) throws {
        print("a new Topic in a form")
        let title = "Title of the new Topic"
        try app.press("New Topic")
        try app.wait("the cursor in the new Topic") { try app.isFocused(title) }
        app.key(53)
        try app.gone(title)
        try app.press("New Topic")
        try app.type("Spanish", into: title)
        try app.see("Press Return in the new Topic, or Escape.")
        try check(try !app.isEnabled("Create"), "a title that is only typed not to be left out of the Goal")
        try shoot(app, "form-new-topic")
        app.key(36)
        try app.gone(title)
        try app.wait("the new Topic to be chosen") { try app.isSelected("Spanish") }
        try check(try app.text(in: "Title") == "Host Mum in May", "the form to keep what was typed")
        try shoot(app, "form-new-topic-chosen")
        try app.press("New Topic")
        try app.type("cooking", into: title)
        app.key(36)
        try app.wait("the Topic of that name to be chosen") { try app.isSelected("Cooking") }
        try app.see("2 of 5")
    }
}
