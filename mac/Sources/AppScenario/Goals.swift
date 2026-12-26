import AppDriving
import CoreGraphics
import LifeOSDomain

/// Asks how each Goal is going, and what its Projects and Routines are doing.
extension Scenario {
    /// In a wider window they have all the room they need, so a cut one gets wider there.
    private func factsFit(_ app: AppDriver, _ facts: [String], beside button: String) throws {
        func widths() throws -> [CGFloat] { try facts.map { try app.area(of: $0, role: "AXStaticText").width } }
        let opened = try app.windowSize(), here = try widths()
        try app.see(button)
        try app.resize(to: CGSize(width: opened.width + 300, height: opened.height))
        try app.wait("the window to be wider") { try app.windowSize().width > opened.width + 200 }
        let whole = try widths()
        try check(zip(here, whole).allSatisfy { abs($0 - $1) < 1 }, "all of what the footer says: \(here) of \(whole) points")
        try app.resize(to: opened)
        try app.wait("the window to be as it was") { try app.windowSize() == opened }
    }

    func goals() async throws {
        try await seed(repository, today: today)
        // Longer ago than any other read goes back.
        let reading = Goal(
            id: RecordID(), aspiration: try await aspiration("A home people visit").id, title: "Read with the kids",
            target: Day(iso: "2027-10-31")!, status: .notStarted, createdOn: Day(iso: "2026-01-05")!)
        try await repository.create(reading)
        try await repository.set(.active, of: reading.id)
        let shelf = Project(
            id: RecordID(), goal: reading.id, title: "Build a shelf", target: Day(iso: "2027-04-30")!, status: .planned)
        try await repository.create(shelf)
        try await repository.set(.active, of: shelf.id)
        let planks = Action(
            title: try Title("Buy the planks"), doDate: Day(iso: "2026-09-12")!, priority: .p2, link: .project(shelf.id))
        try await repository.create(planks)
        try await repository.complete(planks.id, on: Day(iso: "2026-09-12")!)

        let app = try open()
        func goal(_ title: String) async throws -> Goal? { try await life().alignment.goals.first { $0.title == title } }
        let sleep = "Sleep 7.5 hours on average", lasts = "Health that lasts"
        let average = "Sleep 7.0 h, average of 19 days in the last 4 weeks"

        print("the cards of a day")
        try app.see("\(sleep), \(lasts), Nothing today, last done Wed, 62 days to target, \(average)")
        try check(
            try app.value(of: "\(sleep), \(lasts), Nothing today, last done Wed, 62 days to target, \(average)") == "Wed 1 done",
            "the days on the card to be in words")
        try app.see("Read with the kids, A home people visit, Nothing done since 12 Sep, 276 days to target")
        try shoot(app, "goals-day")
        try app.press("Day after")
        try app.see("\(sleep), \(lasts), Nothing this day, 61 days to target, \(average)")
        try app.press("Back to today")
        try app.press("Day before")
        try app.see("\(sleep), \(lasts), 1 done, 63 days to target, Sleep 6.9 h, average of 18 days in the 4 weeks to 27 Jan")
        try shoot(app, "goals-past-day")
        try app.press("Back to today")

        print("the Projects under their Goals")
        try app.press("Project")
        for title in ["Open Fieldnote to customers", "Six months of savings", "Read with the kids"] { try app.see(title) }
        try shoot(app, "goals-projects")
        try app.press("Open the beta")
        try app.enter("Ask Priya for a quote", into: "New Action")
        try app.see("Ask Priya for a quote, P2, serves Open Fieldnote to customers")
        try app.press("Ask Priya for a quote, P2, serves Open Fieldnote to customers")
        try app.press("More for Ask Priya for a quote")
        try app.press("Project of Ask Priya for a quote")
        try shoot(app, "goals-action-project")
        try app.press("Move savings")
        try app.see("Ask Priya for a quote, P2, serves Six months of savings")
        app.key(53)

        print("what was last done")
        try app.press("Alignment Zone")
        try app.press("\(lasts), 2 to fix")
        try app.press("Goal \(sleep), Active")
        try app.see(average)
        try app.see("Last done Wed 27 Jan, Move the phone charger")
        try shoot(app, "goals-page")
        try factsFit(app, [average, "Last done Wed 27 Jan, Move the phone charger"], beside: "Activate Darken the bedroom, \(sleep)")
        try app.press("More for \(sleep)")
        for choice in ["Add a Project", "Add a Routine", "Topics…", "Mark notable…"] { try app.see(choice) }
        try shoot(app, "goals-more")
        app.key(53)
        try app.gone("Add a Routine")
        try app.press("Routine Morning run")
        try app.see("Last done today")
        try app.see("Done once in the last 4 weeks")
        try shoot(app, "goals-routine-times")
        try app.press("Routine Strength session")
        try app.see("Nothing done yet")
        try check(!app.isShowing("Done once in the last 4 weeks"), "no count for a Routine that was never done")
        try app.press("A home people visit, 2 to fix")
        try app.press("Project Build a shelf")
        try app.see("Last done Sat 12 Sep, Buy the planks")

        print("a Routine with days")
        try app.press("Money without worry")
        try app.press("Project Move savings")
        try app.see("Last done Tue 26 Jan, Open a savings account")
        try app.press("Routine Friday money check")
        try app.press("Edit, Friday money check")
        try app.press("Friday")
        try app.press("Save")
        try app.see("Routine, Active, Fri")
        try shoot(app, "goals-routine-days")
        try app.press("Add Friday money check today")
        try app.see("Added for today")
        try shoot(app, "goals-routine-added")

        print("a Routine that waits for its Goal")
        try app.press("Add a Goal")
        try app.type("Speak Spanish with Lucia", into: "Title")
        try app.type("2027-08-31", into: "Target")
        try app.press("Tracker")
        try app.press("Energy")
        try shoot(app, "goals-form")
        try app.press("Create")
        try app.see("Goal, Not started, target 31 Aug")
        try app.see("Energy 3.3 of 5, average of 19 days in the last 4 weeks")
        try app.press("Add a Project or Routine to Speak Spanish with Lucia")
        try app.press("New Routine")
        try app.type("Spanish lesson", into: "Title")
        try app.press("Tuesday")
        try app.press("Friday")
        try app.press("Create")
        try app.see("Starts with the Goal")
        try check(!app.isShowing("Add Spanish lesson today"), "no way to add what does not come yet")
        try app.press("Routine Spanish lesson")
        try app.see("Routine, starts with the Goal, Tue, Fri")
        try shoot(app, "goals-routine-waiting")

        print("a Goal that starts on a later day")
        try app.press("Goal Speak Spanish with Lucia, Not started")
        try app.press("Edit, Speak Spanish with Lucia")
        try app.type("1 September", into: "Starts")
        try app.see("It has to start by its target.")
        try app.type("", into: "Starts")
        try app.press("After this DuoCycle, 1 Mar")
        try app.see("Monday, 1 March")
        try shoot(app, "goals-start-form")
        try app.press("Save")
        try app.see("Goal, Starts 1 Mar, target 31 Aug")
        try app.press("Routine Spanish lesson")
        try app.see("Routine, starts 1 Mar, Tue, Fri")
        try shoot(app, "goals-start")
        try app.press("Goal Speak Spanish with Lucia, Not started")
        try app.press("Activate, Speak Spanish with Lucia")
        try app.see("Add Spanish lesson today")
        try await stored("no start for what has begun") {
            guard let spanish = try await goal("Speak Spanish with Lucia") else { return false }
            return spanish.isActive && spanish.startsOn == nil
        }
        // LifeOS was closed on its day.
        let budget = Goal(
            id: RecordID(), aspiration: try await aspiration("Money without worry").id, title: "Keep a budget",
            target: Day(iso: "2027-10-31")!, status: .notStarted, createdOn: today.adding(-9), startsOn: today.adding(-1))
        try await repository.create(budget)
        try app.press("Overview")
        try app.press("Money without worry, 1 to fix")
        try app.see("Goal Keep a budget, Active")
        try await repository.set(.completed, of: budget.id)
        try app.press("Overview")
        try app.press("Money without worry")
        try app.press("Goal Speak Spanish with Lucia, Active")

        print("another Tracker, then none")
        try app.press("Edit, Speak Spanish with Lucia")
        try app.press("Tracker")
        try app.press("Ran")
        try app.press("Save")
        try app.see("Ran 12 of 19 days in the last 4 weeks")
        let ran = try await life().trackers.first { $0.name == "Ran" }!
        try check(try await goal("Speak Spanish with Lucia")?.tracker == ran.id, "the Goal to name its Tracker")
        try await repository.save(ran.with(isArchived: true))
        try app.press("Overview")
        try app.press("Money without worry")
        try app.press("Goal Speak Spanish with Lucia, Active")
        try app.see("Ran, archived, 12 of 19 days in the last 4 weeks")
        try app.press("Edit, Speak Spanish with Lucia")
        try app.press("Tracker")
        // Offered here only because the Goal has it.
        try app.see("Ran, archived")
        try app.press("No Tracker")
        try app.press("Save")
        try app.gone("Ran, archived, 12 of 19 days in the last 4 weeks")
        try await stored("no Tracker for it") { try await goal("Speak Spanish with Lucia")?.tracker == nil }

        print("one order of Goals")
        let goals = [sleep, "Run a 10K under 60 minutes", "Open Fieldnote to customers", "Six months of savings"]
        try app.press("Knowledge")
        try app.see("Feeding a Goal")
        try shoot(app, "goals-topics")
        let topics = goals.compactMap { goal in app.names().firstIndex { $0.hasPrefix("\(goal), ") || $0 == goal } }
        try check(topics.count == 4 && topics == topics.sorted(), "Topics to list them in the order of Week")
        try app.press("Week")
        try app.see("25–31 January")
        let week = goals.compactMap { goal in app.names().firstIndex { $0.contains(goal) } }
        try check(week.count == 4 && week == week.sorted(), "Week to have that order")

        print("one count of what is left to do")
        let beta = "Open Fieldnote to customers"
        try app.press("DuoCycle")
        try app.see("Nothing planned after 29 Jan")
        try app.see("and 2 more, 1 overdue")
        try shoot(app, "goals-duocycle-count")
        try app.press("Alignment Zone")
        try app.press("Work I would show my kids")
        let count = "+2, 1 overdue, show the Actions of Open the beta"
        try app.see(count)
        try shoot(app, "goals-project-count")

        print("the Actions of a Project")
        try app.press(count)
        try app.see("To do")
        try app.see("Done")
        try shoot(app, "goals-project-actions")
        try app.press("Show Finish the pricing page draft")
        try app.see("End of day")
        try app.press("Alignment Zone")
        try app.press("Work I would show my kids")
        try app.press("Week")

        print("a Goal that counts toward a number")
        let users = Tracker(name: "Beta users", kind: .number(unit: "", decimals: 0))
        try await repository.define(users)
        try await repository.record(.number("8"), for: users.id, on: today.adding(-2), today: today)
        try app.press("Alignment Zone")
        try app.press("Work I would show my kids")
        try app.press("Edit, \(beta)")
        try app.press("Tracker")
        try app.press("Beta users")
        try app.type("2.5", into: "Number to reach")
        try app.see("Whole numbers only")
        try app.type("20", into: "Number to reach")
        try shoot(app, "goals-number-form")
        try app.press("Save")
        try app.see("Beta users, 8 of 20 on 26 Jan")
        try await stored("the number to reach") { try await goal(beta)?.numberToReach == "20" }
        try app.press("DuoCycle")
        try app.see("8 of 20 on 26 Jan")
        try shoot(app, "goals-number-duocycle")

        print("a Project that is due in two days")
        let savings = try await goal("Six months of savings")!
        let tax = Project(id: RecordID(), goal: savings.id, title: "File the tax return", target: today.adding(2), status: .planned)
        try await repository.create(tax)
        try await repository.set(.active, of: tax.id)
        try app.press("Day")
        try app.see("Six months of savings, Money without worry, 3 today, 306 days to target, File the tax return, 2 days left")
        try app.see("\(beta), Work I would show my kids, 2 today, 1 overdue, 120 days to target, Beta users, 8 of 20 on 26 Jan")
        try shoot(app, "goals-project-due")
        try await repository.set(.completed, of: tax.id)
        try app.press("Week")

        print("a week with a Goal that is over")
        try app.see("\(beta), 7 done")
        try app.press("Alignment Zone")
        try app.press("Work I would show my kids")
        try app.press("Complete, \(beta)")
        try await stored("the Goal as completed") { try await goal(beta)?.status == .completed }
        try app.press("Week")
        try app.see("\(beta), Completed, 7 done")
        try app.see("Finish the pricing page draft, planned for Thursday, 28 January")
        try shoot(app, "goals-week-completed")

        print("Pillars that look like what they are")
        try app.press("Alignment Zone")
        try app.press("Overview")
        try app.see("Honesty")
        try shoot(app, "goals-overview")
    }

    private func aspiration(_ title: String) async throws -> LifeAspiration {
        guard let found = try await life().alignment.aspirations.first(where: { $0.title == title }) else {
            throw Failure("there is no Life Aspiration “\(title)”")
        }
        return found
    }
}
