import AppDriving
import CoreGraphics
import LifeOSDomain

/// Corrects, drops, and takes back what is on Day and in a Life Aspiration, with the mouse and with ⌘Z.
extension Scenario {
    func editing() async throws {
        try await seed(repository, today: today)
        let app = try open()
        let backspace: CGKeyCode = 51, enter: CGKeyCode = 36, z: CGKeyCode = 6, space: CGKeyCode = 49
        func action(_ title: String) async throws -> Action? { try await life().actions.first { $0.title.text == title } }
        func stars(_ day: Day) async throws -> [RecordID<Action>] { try await repository.day(day, in: life()).entry.success }
        func undo() { app.key(z, .maskCommand) }

        print("the Action menu keeps open what is not finished")
        try app.press("Dentist at 16:30, Scheduled")
        try app.press("More for Dentist at 16:30")
        try app.see("Drop")
        try shoot(app, "editing-menu")
        try app.enter("4:30 pm", into: "Time of Dentist at 16:30")
        try await stored("the time") { try await action("Dentist at 16:30")?.time?.text == "16:30" }
        try app.see("Saved")
        undo()
        try await stored("no time on ⌘Z in the menu") { try await action("Dentist at 16:30").map { $0.time == nil } == true }
        try app.wait("the field to follow") { try app.text(in: "Time of Dentist at 16:30") == "" }
        try app.enter("4:30 pm", into: "Time of Dentist at 16:30")
        try await stored("the time again") { try await action("Dentist at 16:30")?.time?.text == "16:30" }
        try app.enter("Dentist", into: "Title of Dentist at 16:30")
        try await stored("the new title") { try await action("Dentist")?.time?.text == "16:30" }
        try app.type(String(repeating: "Dentist ", count: 30), into: "Title of Dentist")
        try app.see("Title is longer than 200 characters")
        try app.type("Dentist, bring the X-ray", into: "Title of Dentist")
        try app.see("Press Return to save.")
        try shoot(app, "editing-menu-typed")
        try app.type("Dentist", into: "Title of Dentist")
        try app.press("Priority of Dentist")
        try app.press("Urgent")
        try await stored("the new priority") { try await action("Dentist")?.priority == .urgent }
        try app.press("Cooking")
        try app.press("Money")
        try await stored("both of two quick picks") { try await action("Dentist")?.topics.count == 2 }
        try app.wait("both to show") { app.isShowing("2 of 5") }
        try app.press("Tomorrow")
        try await stored("the date too, from the same menu") { try await action("Dentist")?.doDate == today.adding(1) }
        try app.see("Moved to tomorrow")
        try shoot(app, "editing-moved")

        print("⌘Z, one change at a time")
        undo()
        try await stored("it as due today again") { try await action("Dentist")?.doDate == today }
        try app.wait("it to be selected") { try app.isSelected("Dentist, at 16:30, Urgent") }
        undo()
        undo()
        try await stored("no Topics") { try await action("Dentist")?.topics.isEmpty == true }
        undo()
        try await stored("the old priority") { try await action("Dentist")?.priority == .scheduled }
        undo()
        try await stored("the old title") { try await action("Dentist at 16:30")?.time?.text == "16:30" }
        undo()
        try await stored("no time") { try await action("Dentist at 16:30").map { $0.time == nil } == true }

        print("a Goal that is planned for later in the week")
        let funds = "Compare two index funds", savings = "Six months of savings, Money without worry"
        try app.see("\(savings), 1 today, 306 days to target")
        try app.press("\(funds), P3, serves Six months of savings")
        try app.press("More for \(funds)")
        try app.enter("Saturday", into: "Move to date")
        try app.see("\(savings), Nothing today, next on Sat, 306 days to target")
        try check(try app.value(of: "\(savings), Nothing today, next on Sat, 306 days to target") == "Tue 1 done, Sat planned", "its week to say the same")
        try check(!app.isShowing("Add an Action for Six months of savings"), "nothing to ask for")
        try shoot(app, "editing-next-on-saturday")
        try app.press("Undo")
        try app.see("\(savings), 1 today, 306 days to target")

        print("a starred Action moves and comes back with its star")
        let draft = "Finish the pricing page draft"
        let before = try await stars(today)
        try app.press("\(draft), P1, serves Open Fieldnote to customers")
        try app.press("More for \(draft)")
        try app.press("Mon 1 Feb")
        try app.see("Moved to Mon 1 Feb")
        try await stored("no star for it") { try await stars(today).count == 2 }
        try app.press("Undo")
        try await stored("the star in its place") { try await stars(today) == before }
        try app.gone("Moved to Mon 1 Feb")

        print("dropping")
        try app.press("Renew car insurance, Urgent")
        try app.press("More for Renew car insurance")
        try app.press("Drop")
        try await stored("it as dropped") { try await action("Renew car insurance")?.droppedOn == today }
        try app.see("Backlog, 1")
        try app.see("Dropped, 1")
        try app.see("6 of 12 serve a Goal")
        try shoot(app, "editing-dropped")
        try check(try await stars(today.adding(-2)).count == 3, "the star of a day that passed to stay")
        try app.wait("the next Action to be selected") {
            try app.isSelected("Reply to Anika about the contract, P1, serves Open Fieldnote to customers")
        }
        // The keyboard drops too, and the list goes on from there.
        app.key(backspace)
        try await stored("the next one as dropped") {
            try await action("Reply to Anika about the contract")?.droppedOn == today
        }
        try app.see("Dropped, 2")
        undo()
        try await stored("it as open") { try await action("Reply to Anika about the contract")?.isOpen == true }
        try app.press("Restore Renew car insurance")
        try await stored("the other as open") { try await action("Renew car insurance")?.isOpen == true }
        try app.see("Backlog, 2")
        undo()
        try await stored("it as dropped again") { try await action("Renew car insurance")?.droppedOn == today }

        print("a past day keeps what was dropped after it")
        try app.press("Day before")
        try app.press("Day before")
        try app.see("Tuesday, 26 January")
        try app.see("A success if, 2 of 3 done")
        try app.see("Dropped 28 Jan")
        try shoot(app, "editing-past-day")
        try app.press("Back to today")

        print("a new Action")
        try app.focus("New Action")
        app.typeKeys("Buy cofee")
        app.key(enter)
        try await stored("the Action") { try await action("Buy cofee")?.isOpen == true }
        try app.wait("the field to be empty") { try app.text(in: "New Action") == "" }
        app.typeKeys("Buy co")
        try app.wait("the typing") { try app.text(in: "New Action") == "Buy co" }
        undo()
        try app.wait("⌘Z to take back the typing") { try app.text(in: "New Action") == "" }
        try check(try await action("Buy cofee")?.isOpen == true, "the Action to stay while there is typing to undo")
        undo()
        try await stored("it as dropped") { try await action("Buy cofee")?.droppedOn == today }

        print("completing and starring")
        app.key(53)
        app.key(125)
        let call = "Call Mum about the March visit, P2"
        try app.press(call)
        app.key(space)
        try await stored("it as done") { try await action("Call Mum about the March visit")?.isDone == true }
        undo()
        try await stored("it as open") { try await action("Call Mum about the March visit")?.isOpen == true }
        try app.press("Star Call Mum about the March visit")
        try await stored("no star") { try await stars(today).count == 2 }
        undo()
        try await stored("its star in the same place") { try await stars(today) == before }

        print("Tracker values")
        func value(_ name: String) async throws -> TrackedValue? {
            let day = try await repository.day(today, in: life())
            return day.life.trackers.first { $0.name == name }.flatMap { day.values[$0.id] }
        }
        try check(try await value("Sleep") == .number("7.4"), "a night of 7.4 h")
        try app.enter("74", into: "Sleep")
        try await stored("the slip") { try await value("Sleep") == .number("74") }
        try app.see("Usually about 6.8 h")
        try app.press("Energy 3")
        try await stored("the point") { try await value("Energy") == .scale(3) }
        undo()
        try await stored("the point as it was") { try await value("Energy") == .scale(4) }
        try app.see("Energy is 4 of 5 again")
        undo()
        try await stored("the night as it was") { try await value("Sleep") == .number("7.4") }
        try app.see("Sleep is 7.4 h again")
        try app.wait("the field to follow") { try app.text(in: "Sleep") == "7.4" }
        try app.gone("Usually about 6.8 h")
        try shoot(app, "editing-value-undone")
        try app.press("End of day")
        try app.see("Values save as you go")
        try app.press("Clear Sleep")
        try await stored("no value") { try await value("Sleep") == nil }
        undo()
        try await stored("the cleared value again") { try await value("Sleep") == .number("7.4") }
        undo()
        try await Task.sleep(for: .milliseconds(500))
        try check(try await stars(today) == before, "no Action behind the panel to change")
        try app.press("Close")

        print("⌘Z has an end")
        try app.press("Week")
        try app.press("Day")
        try app.see("Dropped, 2")
        undo()
        try await Task.sleep(for: .milliseconds(500))
        try check(try await action("Buy cofee")?.isDropped == true, "nothing from before Week to be taken back")

        print("a Project")
        func project(_ title: String) async throws -> Project? {
            try await life().alignment.projects.first { $0.title == title }
        }
        try app.press("Alignment Zone")
        try app.press("Health that lasts, 2 to fix")
        try app.press("Project Buy race shoes")
        try app.press("Edit, Buy race shoes")
        try app.see("Edit Project")
        try app.see("Saturday, 16 January")
        try app.type("Buy trail shoes", into: "Title")
        try app.type("1 March", into: "Target")
        try shoot(app, "editing-project")
        try app.press("Save")
        try app.gone("Edit Project")
        try await stored("the Project, still completed") {
            let shoes = try await project("Buy trail shoes")
            return shoes?.target.iso == "2027-03-01" && shoes?.status == .completed
        }
        try app.see("Project, Completed, target 1 Mar")

        print("dropping a Project, and thinking again")
        let knee = "Fix the left knee", physio = "Book physio for the left knee"
        let starred = try await stars(today)
        try app.press("Project \(knee)")
        try app.press("Drop, \(knee)")
        try await stored("it as dropped") { try await project(knee)?.status == .dropped }
        try await stored("its Action as dropped") { try await action(physio)?.droppedOn == today }
        try app.see("Dropped, with 1 Action")
        try app.see("Project, Dropped, target 28 Feb")
        try shoot(app, "editing-project-dropped")
        undo()
        try await stored("it as active") { try await project(knee)?.status == .active }
        try await stored("its Action as open") { try await action(physio)?.isOpen == true }
        try check(try await stars(today) == starred, "every star to be where it was")
        try app.see("Project, Active, target 28 Feb")

        print("dropping a Routine, and thinking again")
        let strength = "Strength session"
        func routine() async throws -> Routine? { try await life().alignment.routines.first { $0.title == strength } }
        try app.press("Add \(strength) today")
        try app.press("Routine \(strength)")
        try app.see("Added for today")
        try app.press("Drop, \(strength)")
        try await stored("it as dropped") { try await routine()?.status == .dropped }
        try await stored("its Action as dropped") { try await action(strength)?.droppedOn == today }
        try app.see("Dropped, with 1 Action")
        try app.see("Routine, Dropped, added by hand")
        try app.gone("Add \(strength) today")
        try shoot(app, "editing-routine-dropped")
        undo()
        try await stored("it as active") { try await routine()?.status == .active }
        try await stored("its Action as open") { try await action(strength)?.isOpen == true }
        try app.see("Added for today")
        try app.press("Drop, \(strength)")
        try app.see("Resume, \(strength)")

        print("dropping a Goal with all that is under it, and thinking again")
        func goal(_ title: String) async throws -> Goal? { try await life().alignment.goals.first { $0.title == title } }
        let run = "Run a 10K under 60 minutes"
        /// What a drop can reach, but the days that Routines will come on.
        func everything() async throws -> (Alignment, [Action]) {
            let life = try await life()
            return (life.alignment, life.actions.filter { !$0.isExpected }.sorted { $0.id.text < $1.id.text })
        }
        let was = try await everything()
        let serving = was.1.filter { $0.isOpen && was.0.goal(servedBy: $0)?.title == run }
        try app.press("Goal \(run), Active")
        try app.press("Drop, \(run)")
        try await stored("it as dropped") { try await goal(run)?.status == .dropped }
        let left = try await everything()
        try check(!left.1.contains { $0.isOpen && left.0.goal(servedBy: $0)?.title == run }, "none of its Actions to be open")
        try app.see("Dropped, with 3 Projects and \(serving.count) Actions")
        try shoot(app, "editing-goal-and-projects-dropped")
        try app.press("Day")
        try app.see("\(physio), P2, serves \(run), dropped")
        try shoot(app, "editing-goal-dropped-day")
        undo()
        try await stored("it as active") { try await goal(run)?.status == .active }
        let now = try await everything()
        try check(now.0 == was.0 && now.1 == was.1, "every Project and Action to be as it was")
        try check(try await routine()?.status == .dropped, "the Routine that was dropped before to stay so")
        try check(try await stars(today) == starred, "every star to be where it was")
        try shoot(app, "editing-goal-undone-day")
        try app.press("Alignment Zone")
        try app.press("Health that lasts, 2 to fix")

        print("dropping a Goal that is not started, and thinking again")
        let swim = "Swim 1 km without stopping"
        try app.press("Goal \(swim), Not started")
        try app.press("Drop, \(swim)")
        try await stored("it as dropped") { try await goal(swim)?.status == .dropped }
        try app.see("Goal, Dropped, target 30 Sep")
        try app.see("Undo")
        try shoot(app, "editing-goal-dropped")
        undo()
        try await stored("it as not started") { try await goal(swim)?.status == .notStarted }
        try app.see("Goal, Not started, target 30 Sep")
        try app.press("Drop, \(swim)")
        try await stored("it as dropped") { try await goal(swim)?.status == .dropped }
        try app.see("Goal, Dropped, target 30 Sep")
        try app.press("Day")
        try app.see("Thursday, 28 January")
        undo()
        try await stored("it as not started from Day too") { try await goal(swim)?.status == .notStarted }

        print("putting a Life Aspiration away, and taking it up again")
        let home = "A home people visit", health = "Health that lasts"
        func isActive(_ title: String) async throws -> Bool? {
            try await life().alignment.aspirations.first { $0.title == title }?.isActive
        }
        try app.see("Add a Goal to \(home)")
        try app.press("Alignment Zone")
        try app.press("\(home), 1 to fix")
        try app.press("Make Life Aspiration inactive, \(home)")
        try await stored("it as inactive") { try await isActive(home) == false }
        try app.see("“\(home)” is inactive")
        try app.see("This Life Aspiration is inactive")
        try app.see("\(home), inactive")
        try app.see("Undo")
        try shoot(app, "editing-aspiration-inactive")
        undo()
        try await stored("it as active") { try await isActive(home) == true }
        try app.see("\(home), 1 to fix")
        try app.press("Make Life Aspiration inactive, \(home)")
        try app.see("\(home), inactive")
        try app.press("\(health), 2 to fix")
        try app.press("Make Life Aspiration inactive, \(health)")
        try app.see("“\(health)” is inactive, and 1 Routine stops with it")
        try app.see("Stopped with the Life Aspiration")
        try app.see("It asks for nothing until then.")
        try check(!app.isShowing("Nothing planned"), "no Goal in it to ask for a plan")
        try shoot(app, "editing-aspiration-with-goals-inactive")
        try app.press("Day")
        try app.gone("Add a Goal to \(home)")
        try shoot(app, "editing-aspiration-inactive-day")
        try app.press("DuoCycle")
        try app.see("Needs attention, 0")
        try app.see("Run a 10K under 60 minutes")
        try shoot(app, "editing-aspiration-inactive-duocycle")
        try app.press("Alignment Zone")
        try app.press("Overview")
        try app.see("\(home), No active Goal, Inactive")
        try app.see("\(health), 2 active Goals, Inactive")
        try shoot(app, "editing-aspiration-inactive-overview")
        try app.press("\(health), inactive")
        try app.press("Make Life Aspiration active, \(health)")
        try await stored("it as active") { try await isActive(health) == true }
        try app.see("“\(health)” is active again")
        try app.see("\(health), 2 to fix")

        print("letting the last Goal of a Life Aspiration go")
        let money = "Money without worry", last = "Six months of savings", rest = "Make Life Aspiration inactive, \(money)"
        func restsAndComesBack(_ place: String, shot: String) async throws {
            try app.press(rest)
            try await stored("it as inactive, from \(place)") { try await isActive(money) == false }
            try app.see("“\(money)” is inactive")
            try app.see("Undo")
            try shoot(app, shot)
            app.key(53)
            undo()
            try await stored("it as active, from \(place)") { try await isActive(money) == true }
            try app.see("Undone")
        }
        try app.press(money)
        try app.press("Goal \(last), Active")
        try app.press("Drop, \(last)")
        try app.press("What to fix in \(money)")
        try app.see("No active Goal")
        try app.see("Add a Goal to \(money)")
        try check(app.names().count { $0 == rest } == 2, "the list to offer it too, beside the button of the page")
        try shoot(app, "editing-last-goal-dropped")
        app.key(53)
        try app.press("Overview")
        try app.press("What to fix in \(money)")
        try await restsAndComesBack("Overview", shot: "editing-rest-overview")
        try app.press("DuoCycle")
        try app.see("Needs attention, 3")
        try shoot(app, "editing-rest-duocycle-before")
        try await restsAndComesBack("DuoCycle", shot: "editing-rest-duocycle")
        try app.press("Week")
        let unserved = "1 aspiration without an active Goal"
        try app.press(unserved)
        try await restsAndComesBack("Week", shot: "editing-rest-week")
        try app.press("Open review")
        try app.see("What you wrote")
        try app.press(unserved)
        try app.press(rest)
        try await stored("it as inactive, from the weekly review") { try await isActive(money) == false }
        app.key(53)
        try app.gone("Nothing left to fix.")
        try app.see("“\(money)” is inactive")
        try shoot(app, "editing-rest-review")
        try app.press("Undo")
        try await stored("it as active, from the weekly review") { try await isActive(money) == true }
    }
}
