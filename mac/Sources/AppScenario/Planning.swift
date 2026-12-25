import AppDriving
import LifeOSDomain

/// Plans ahead and reviews, and goes from each count to what it counts and to what fixes it.
extension Scenario {
    func planning() async throws {
        try await firstGoal()
        try await seed(repository, today: today)
        try await repository.save(
            AnnualReview(year: 2026, nextFocus: "Fewer things, finished.\nHealth before work.", isComplete: true))
        let app = try open()
        let friday = today.adding(1), nextMonday = today.monday.adding(7)
        let sleep = "Sleep 7.5 hours on average", lasts = "Health that lasts"
        let stalled = "1 Project with no next Action", unserved = "2 aspirations without an active Goal"
        let expense = "File the expenses", invites = "Send the beta invites"
        func day(_ day: Day) async throws -> DailyEntry { try await repository.day(day, in: life()).entry }
        func action(_ title: String) async throws -> Action? { try await life().actions.first { $0.title.text == title } }
        func notes(_ monday: Day) async throws -> String { try await repository.week(monday, in: life()).review.notes }

        print("the success Actions of a coming day")
        try app.press("Day after")
        try app.see("\(invites), P2, serves Open Fieldnote to customers")
        try app.enter(expense, into: "New Action")
        try app.press("Star \(invites)")
        try app.see("A success if, 1")
        try app.press("Star \(expense)")
        try app.see("A success if, 2")
        try await stored("both stars on Friday") { try await day(friday).success.count == 2 }
        try shoot(app, "planning-coming-day")
        try app.press("\(expense), P2")
        try app.press("More for \(expense)")
        try app.press("Mon 1 Feb")
        try app.see("A success if, 1")
        try await stored("no star for what moved on") {
            let invited = try await action(invites)?.id
            let (left, new) = (try await day(friday), try await day(nextMonday))
            return left.success == [invited] && new.success.isEmpty
        }

        print("a coming day’s Action that is done today")
        try app.press("Complete \(invites)")
        try app.see("Done today. It is in today’s list.")
        try shoot(app, "planning-done-ahead")
        try await stored("it as done today") { try await action(invites)?.completedOn == today }
        try app.press("Back to today")
        try app.press("Star \(invites)")
        try app.see("Only Actions of today can be starred. This is one of 29 Jan.")
        try shoot(app, "planning-no-star")
        try app.press("Day after")
        try app.see("Friday, 29 January")
        app.key(6, .maskCommand)
        try await stored("it as open, with its star") {
            guard let invited = try await action(invites) else { return false }
            let starred = try await day(friday).success
            return invited.isOpen && starred == [invited.id]
        }

        print("a Goal with nothing planned, in Week")
        try app.press("Week")
        try app.press("Next week")
        try app.see("Activate Darken the bedroom for \(sleep)")
        try shoot(app, "planning-next-week")
        try app.press("Activate Darken the bedroom for \(sleep)")
        try app.press("Add an Action for \(sleep)")
        try app.see("Monday, 1 February")
        try app.enter("Measure the windows", into: "New Action")
        try app.see("Measure the windows, P2, serves \(sleep)")
        try await stored("it on the Monday of that week") { try await action("Measure the windows")?.doDate == nextMonday }

        print("the review beside next week")
        try app.press("Week")
        try app.see("1–7 February")
        try app.see("25 Jan – 31 Jan")
        try app.see("3 reflections")
        try app.press("Open review")
        try app.see("What you wrote")
        try app.see("What you did, 19")
        // The drawer covers next week, so this only closes it.
        try app.press("2 Goals with nothing planned")
        try app.gone("What you did, 19")
        try app.gone("2 Goals with nothing planned")
        try app.press("Back to this week")
        try app.see("25–31 January")
        try shoot(app, "planning-review-next-week")
        try app.press("2 Goals with nothing planned")
        try app.see("1–7 February")
        try app.press("Open review")
        try shoot(app, "planning-review-done")
        try app.type("Fewer calls next week.", into: "Weekly notes", role: "AXTextArea")
        try app.press("Close weekly review")
        try await stored("the notes with the week they are about") {
            let (this, next) = (try await notes(today.monday), try await notes(nextMonday))
            return this == "Fewer calls next week." && next.isEmpty
        }
        try app.see("Notes, 3 reflections")
        try app.press("Plan next week")
        try await stored("the step on this week’s review") {
            try await repository.week(today.monday, in: life()).review.done.contains(.planNextWeek)
        }
        try app.see("3 of 5")
        try shoot(app, "planning-review-footer")

        print("from a count to what it counts")
        try app.press("Open review")
        try app.see("What you wrote")
        try app.press(stalled)
        try app.see("Add an Action to Pick a race and register")
        try shoot(app, "planning-review-drawer")
        // The review is on next week, so its Monday is the day to begin with.
        try app.press("Add an Action to Pick a race and register")
        try app.see("Monday, 1 February")
        try app.type("Compare three races", into: "Next Action")
        try app.type("wednesday", into: "Do Date")
        try app.see("Wednesday, 3 February")
        try app.type("Compare three races by 5 feb", into: "Next Action")
        try app.see("Wednesday, 3 February, by Friday, 5 February")
        try shoot(app, "planning-review-add")
        try app.press("Add the Action")
        try app.see("“Compare three races” is added to Wednesday, 3 February.")
        try app.see("Nothing left to fix.")
        try shoot(app, "planning-review-added")
        try await stored("the next Action of the Project") {
            try await action("Compare three races").map { $0.doDate == nextMonday.adding(2) && $0.deadline == nextMonday.adding(4) } == true
        }
        app.key(53)
        try app.see("What you did, 19")
        try app.press("Close weekly review")
        try app.see("Compare three races, planned for Wednesday, 3 February")
        try app.see(unserved)
        try app.gone(stalled)

        print("a Routine that is never done")
        let run = try await life().alignment.goals.first { $0.title == "Run a 10K under 60 minutes" }!
        try await repository.create(
            Routine(id: RecordID(), goal: run.id, title: "Stretch", status: .active, createdOn: today.adding(-28)))
        // Another screen reads again.
        try app.press("Day")
        try app.press("Week")
        try app.press("1 Routine that is not done")
        try app.see("Never done")
        try shoot(app, "planning-idle-routine")
        try app.press("Set days for Stretch")
        try app.see("Edit Routine")
        try app.press("Wednesday")
        try app.press("Save")
        try app.gone("1 Routine that is not done")

        try app.press(unserved)
        try app.see("No active Goal")
        try shoot(app, "planning-review-list")
        app.key(53)

        print("a Goal with nothing planned, on its page")
        let windows = try await action("Measure the windows")!
        try await repository.drop(windows.id, on: today)
        try app.press("Alignment Zone")
        try app.press("\(lasts), 2 to fix")
        try app.press("What to fix in \(lasts)")
        try app.see("Add an Action for \(sleep)")
        try shoot(app, "planning-aspiration-list")
        app.key(53)
        try app.press("Goal \(sleep), Active")
        try app.see("Nothing planned")
        try shoot(app, "planning-aspiration")
        try app.press("Add an Action, \(sleep)")
        try app.see("Thursday, 28 January")
        try app.enter("Order the blinds", into: "New Action")
        try app.see("Order the blinds, P2, serves \(sleep)")
        try app.press("Alignment Zone")
        try app.press(lasts)

        print("the fixed dates of a year")
        func date(_ title: String, _ day: String, due: String? = nil) async throws {
            let action = Action(title: try Title(title), doDate: Day(iso: day)!, priority: due == nil ? .scheduled : .p2)
            try await repository.create(action)
            if let due { try await repository.setDeadline(Day(iso: due)!, of: action.id) }
        }
        try await date("Mum arrives", "2027-03-12")
        try await date("Mum flies home", "2027-03-16")
        try await date("Parents’ evening at the new school", "2027-04-06")
        try await date("File the taxes", "2027-06-01", due: "2027-06-30")
        try await date("Christmas with Ana’s parents", "2027-12-24")
        try app.press("Focus Zone")
        try app.press("Year")
        try app.see("Fixed dates, 6 to come")
        try app.see("Compare three races, due 5 Feb")
        try app.see("File the taxes, due 30 Jun")
        try shoot(app, "planning-year-dates")
        try app.press("Mum arrives, 12 Mar; Mum flies home, 16 Mar")
        try shoot(app, "planning-year-dates-open")
        try app.press("Mum flies home, 16 Mar")
        try app.see("Tuesday, 16 March")
        try app.press("Year")
        try app.press("File the taxes, due 30 Jun")
        try app.see("Tuesday, 1 June")

        print("the focus of a year")
        let focus = "Fewer things, finished. Health before work."
        try app.press("Focus Zone")
        try app.press("Year")
        try app.see("Focus for 2027: \(focus)")
        try shoot(app, "planning-year-focus")
        try app.press("Open annual review")
        try app.see("Focus for 2027")
        try shoot(app, "planning-annual-focus")
        try app.press("Year")
        try app.press("Focus for 2027: \(focus)")
        try app.see("Next year’s focus")
    }

    /// Leads from an active Goal and nothing else to its first Action. The Goal is complete after it.
    private func firstGoal() async throws {
        print("a Goal before the first Action")
        let spanish = LifeAspiration(id: RecordID(), title: "At home in two languages", isActive: true)
        try await repository.create(spanish)
        let talk = Goal(
            id: RecordID(), aspiration: spanish.id, title: "Hold a conversation", target: Day(iso: "2027-06-30")!,
            status: .notStarted, createdOn: today)
        try await repository.create(talk)
        try await repository.set(.active, of: talk.id)
        let app = try open()
        try app.see("Nothing planned for today")
        try app.see("Hold a conversation, At home in two languages, Nothing today, 153 days to target")
        try check(!app.isShowing("0 of 0 serve a Goal"), "no count of nothing")
        try shoot(app, "planning-first-goal")
        try app.press("Add a Project for Hold a conversation")
        try app.type("Find a teacher", into: "Title")
        try app.enter("28 February", into: "Target")
        try app.press("Activate Find a teacher for Hold a conversation")
        try app.see("“Find a teacher” is active")
        try app.press("Add an Action for Hold a conversation")
        try app.enter("Ask Lucia who she knows", into: "New Action")
        try app.see("Ask Lucia who she knows, P2, serves Hold a conversation")
        app.quit()
        let life = try await life()
        try await repository.complete(life.actions.first { $0.title.text.hasPrefix("Ask Lucia") }!.id, on: today)
        try await repository.set(.completed, of: life.alignment.projects[0].id)
        try await repository.set(.completed, of: talk.id)
    }
}
