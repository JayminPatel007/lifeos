import AppDriving
import CoreGraphics
import LifeOSDomain

/// Uses every control that saves, and checks what the server stored.
extension Scenario {
    /// Each part of https://www.markdownguide.org/extended-syntax/ on the page of Guiding Principles.
    private func markdown(_ app: AppDriver) async throws {
        print("Markdown")
        let text = """
            # What I live by

            [Go to how I decide](#decide)

            *Early* and **kindly**, ~~not later~~, with ==full attention==.[^why]
            H~2~O before coffee, the 2^nd^ cup at ten :coffee:, and `no phone`. More at https://example.com/~me.

            | When | What | Hours |
            | :--- | :---: | ---: |
            | Morning | Deep **work** | 3 |
            | Evening | Family, and a longer line of text that has to go on in a second one | 2.5 |

            - [x] Sleep before work
            - [ ] Move every day
              1. Walk
              2. Run

            Honesty
            : Say it early.
            : Say it kindly.

            > Two things fill the mind.
            > - The starry sky

            ```
            if tired { rest() }
            ```

            ---

            \(Array(repeating: "A paragraph to scroll past, so that the links have somewhere to go.", count: 12).joined(separator: "\n\n"))

            ## How I decide {#decide}

            Sleep on it.

            [^why]: Attention is the rarest gift.
            """
        try app.press("Edit Guiding Principles")
        try app.type(text, into: "Guiding Principles", role: "AXTextArea")
        try app.press("Save")
        for shown in ["What I live by", "Morning", "Done", "Open", "Say it early.", "The starry sky", "if tired { rest() }", "How I decide"] {
            try app.see(shown)
        }
        try await stored("the Markdown as it was typed") { try await repository.guidingPrinciples().text == text }
        try shoot(app, "principles-markdown")
        let link = "Go to how I decide", role = "AXStaticText"
        let top = try app.area(of: link, role: role).minY
        try app.click(link, role: role)
        try app.wait("the page to scroll to the heading") { try app.area(of: link, role: role).minY < top - 200 }
        try shoot(app, "principles-markdown-end")
        let end = try app.area(of: link, role: role).minY
        try app.press("Back to the text of footnote 1")
        try app.wait("the page to scroll back") { try app.area(of: link, role: role).minY > end + 200 }
    }

    func changes() async throws {
        try await seed(repository, today: today)
        let app = try open()
        func action(_ title: String) async throws -> Action? { try await life().actions.first { $0.title.text == title } }
        func day() async throws -> DaySnapshot { try await repository.day(today, in: life()) }

        print("Day")
        try app.see("6 of 13 serve a Goal")
        try app.press("Complete Fix the sign-up email")
        try await stored("it as done today") { try await action("Fix the sign-up email")?.completedOn == today }
        try app.wait("the box to be checked") { try app.value(of: "Complete Fix the sign-up email") == "done" }
        try app.press("Complete Fix the sign-up email")
        try await stored("it as open again") { try await action("Fix the sign-up email")?.isDone == false }

        try app.enter("Buy coffee", into: "New Action")
        try app.see("Buy coffee, P2")
        try await stored("the new Action") { try await action("Buy coffee")?.doDate == today }
        try app.press("Star Buy coffee")
        try app.seeUncovered("Three is the most for one day.")
        try shoot(app, "fourth-star")
        try check(try await day().entry.success.count == 3, "three stars to be the most")

        print("the Action menu")
        try app.press("Buy coffee, P2")
        try app.press("More for Buy coffee")
        try app.press("Cooking")
        try await stored("its Topic") { try await action("Buy coffee")?.topics.count == 1 }
        try app.press("Project of Buy coffee")
        try app.press("Move savings")
        try await stored("its Project") { try await action("Buy coffee")?.link != Action.Link.none }
        try app.press("Mark notable…")
        try app.enter("The good beans.", into: "Why")
        try await stored("the Notable") { try await life().notables.first?.note == "The good beans." }
        try app.gone("Mark notable")
        try app.press("More for Buy coffee")
        try app.enter("soon", into: "Move to date")
        try app.see("Not a date. Try 1 May.")
        try app.enter("31 feb", into: "Move to date")
        try app.see("February has no 31st.")
        try shoot(app, "menu-date")
        try app.type("next Thursday", into: "Move to date")
        try app.see("Thursday, 4 February, 0 planned")
        try shoot(app, "menu-weekday")
        try app.enter("in 3 weeks", into: "Move to date")
        try await stored("it in three weeks") { try await action("Buy coffee")?.doDate == Day(iso: "2027-02-18") }
        try app.press("Undo")
        try app.press("More for Buy coffee")
        try app.type("in 3 weeks", into: "Move to date")
        try app.see("Thursday, 18 February, 0 planned")
        try shoot(app, "menu-in-3-weeks")
        try app.press("Tomorrow")
        try await stored("its new day") { try await action("Buy coffee")?.doDate == today.adding(1) }
        try app.gone("Buy coffee, P2, serves Six months of savings")

        print("an Action left over from another day")
        try app.press("Renew car insurance, Urgent")
        try app.press("More for Renew car insurance")
        try app.see("Tomorrow")
        try shoot(app, "menu-backlog")
        // The view switch has no Today, so this is the menu's.
        try app.press("Today")
        try await stored("it as due today") { try await action("Renew car insurance")?.doDate == today }
        try app.see("Backlog, 1")
        try app.see("Star Renew car insurance")

        print("the time of an Action")
        try app.press("Renew car insurance, Urgent")
        try app.press("More for Renew car insurance")
        try app.enter("half three", into: "Time of Renew car insurance")
        try app.see("Such as 15:30 or 3:30 pm.")
        try app.type("3:30 pm", into: "Time of Renew car insurance")
        try app.see("3:30 pm. Press Return to save.")
        try shoot(app, "menu-time")
        try app.enter("3:30 pm", into: "Time of Renew car insurance")
        try await stored("its time") { try await action("Renew car insurance")?.time?.text == "15:30" }
        try app.see("Renew car insurance, at 15:30, Urgent")
        try app.enter("", into: "Time of Renew car insurance")
        try await stored("no time") { try await action("Renew car insurance").map { $0.time == nil } == true }

        print("a time moves a success Action up")
        app.key(53)
        try app.gone("Move to")
        let draft = "Finish the pricing page draft, P1, serves Open Fieldnote to customers", mum = "Call Mum about the March visit"
        func comesFirst(_ title: String, _ other: String) -> Bool {
            let names = app.names()
            return names.firstIndex(of: title)! < names.firstIndex(of: other)!
        }
        try check(comesFirst(draft, "\(mum), P2"), "P1 above P2 while neither has a time")
        try app.press("\(mum), P2")
        try app.press("More for \(mum)")
        try app.enter("9:00", into: "Time of \(mum)")
        try app.see("\(mum), at 09:00, P2")
        try check(comesFirst("\(mum), at 09:00, P2", draft), "the one with a time on top")
        app.key(53)
        try app.gone("Move to")
        try shoot(app, "success-by-time")
        try app.press("More for \(mum)")
        try app.enter("", into: "Time of \(mum)")
        try await stored("no time") { try await action(mum).map { $0.time == nil } == true }

        print("the keyboard")
        app.key(53)
        try app.gone("Move to")
        app.key(53)
        app.key(125)
        app.key(49)
        try await stored("what Space completed") {
            try await action("Finish the pricing page draft")?.completedOn == today
        }
        // Space does nothing while the last change saves.
        let box = "Complete Finish the pricing page draft"
        try app.wait("the box to be checked") { try app.value(of: box) == "done" && app.isEnabled(box) }
        app.key(49)
        try await stored("it as open again") { try await action("Finish the pricing page draft")?.isDone == false }

        print("a number in the footer")
        func number(_ name: String) async throws -> TrackedValue? {
            let day = try await day()
            return day.life.trackers.first { $0.name == name }.flatMap { day.values[$0.id] }
        }
        try app.enter("7:15", into: "Sleep")
        try app.see("Not a number")
        try app.type("7.2", into: "Sleep")
        try app.gone("Not a number")
        try app.press("Energy 3")
        try await stored("the Energy value") { try await number("Energy") == .scale(3) }
        try app.press("Energy 4")
        try await stored("the next Energy value") { try await number("Energy") == .scale(4) }
        app.key(48)
        try await stored("the corrected number") { try await number("Sleep") == .number("7.2") }

        /// The time strip and the head of Week both open a day, so some are there twice before.
        func addsNoControlTwice(_ button: String, _ shown: String) throws {
            let before = Set(try app.controlsThereTwice())
            try app.press(button)
            try app.see(shown)
            let twice = Set(try app.controlsThereTwice()).subtracting(before)
            try check(twice.isEmpty, "“\(button)” to show no control a second time: \(twice.sorted())")
        }
        print("End of day")
        let title = try app.area(of: "End of day")
        try addsNoControlTwice("End of day", "Values save as you go")
        try check(!app.isShowing("Reflection"), "no second field for the reflection")
        try check(try app.area(of: "End of day") == title, "the title to stay where it was")
        try app.press("Clear Energy")
        try app.press("Ran No")
        try app.enter("2.55", into: "Deep work")
        try app.see("At most 1 decimal place")
        try app.enter("2.5", into: "Deep work")
        try app.gone("At most 1 decimal place")
        try app.type("Slow start,\ngood finish.", into: "Long reflection", role: "AXTextArea")
        try app.press("Done")
        try await stored("the values and the reflection") {
            let day = try await day()
            let values = Dictionary(uniqueKeysWithValues: day.life.trackers.map { ($0.name, day.values[$0.id]) })
            return values["Energy"] == .some(nil) && values["Ran"] == .yesNo(false) && values["Deep work"] == .number("2.5")
                && day.entry.reflection == "Slow start,\ngood finish."
        }
        try app.gone("Long reflection")
        try app.see("Reflection")
        try app.press("End of day")
        try app.see("Long reflection")
        try app.press("End of day")
        try app.gone("Long reflection")
        try app.see("Reflection")

        print("other days")
        try app.press("Day before")
        try app.see("Wednesday, 27 January")
        try app.see("Reply to Anika about the contract, P1, serves Open Fieldnote to customers")
        try app.see("A success if, 2 of 3 done")
        try app.see("Hill session was a success Action")
        try shoot(app, "past-day")
        try app.press("Back to today")

        print("Week")
        func review() async throws -> WeeklyReview { try await repository.week(today.monday, in: life()).review }
        try app.press("Week")
        try app.press("Plan next week")
        try await stored("the step") { try await review().done.contains(.planNextWeek) }
        try addsNoControlTwice("Open review", "What you wrote")
        try check(!app.isShowing("Open review"), "nothing to open what is open")
        try app.type("Mornings work.", into: "Weekly notes", role: "AXTextArea")
        try app.press("Close weekly review")
        try app.gone("What you wrote")
        for name in ["Open review", "Complete weekly review", "Plan next week"] { try check(app.isShowing(name), "“\(name)” in the footer again") }
        try await stored("the notes when the drawer closed") { try await review().notes == "Mornings work." }
        try app.press("Complete weekly review")
        try app.see("Reopen")
        try await stored("the review as complete") { try await review().isComplete }
        try app.press("Reopen")
        try await stored("it as open") { try await !review().isComplete }
        let missing = ["1 aspiration without an active Goal", "1 Project with no next Action"]
        for count in missing { try app.see(count) }
        try app.press("Next week")
        try app.see("1–7 February")
        try shoot(app, "next-week")
        try app.press("Previous week")
        try app.press("Previous week")
        try app.see("18–24 January")
        // Its review is complete, so what is missing now is not about it.
        for count in missing { try app.gone(count) }
        try app.press("Open review")
        for count in missing { try app.gone(count) }
        try shoot(app, "last-week")
        try app.press("Close weekly review")

        print("DuoCycle")
        try app.press("DuoCycle")
        // The second comes before the first is saved.
        try app.press("Mark Run 8 km without walking achieved")
        try app.press("Mark Twenty people using the beta achieved")
        try await stored("both priorities as achieved") { try await life().duoCycle?.priorities.allSatisfy(\.isAchieved) == true }
        try app.press("Plan the next DuoCycle")
        try app.type("Finish a 10K without stopping", into: "Priority 1")
        try app.press("Goal of priority 1")
        try app.see("Swim 1 km without stopping, Not started")
        try shoot(app, "duocycle-goals")
        try app.press("Run a 10K under 60 minutes")
        try app.press("Create")
        try app.see("The next DuoCycle starts on Monday, 1 March.")
        try check(try await life().nextDuoCycle?.priorities[0].goal != nil, "the next DuoCycle to have its Goal")
        try app.press("Edit the next DuoCycle")
        try app.see("Edit DuoCycle")
        try app.type("Host Mum in March", into: "Priority 2")
        try shoot(app, "duocycle-next")
        try app.press("Save")
        try await stored("the next DuoCycle’s second priority") {
            try await life().nextDuoCycle?.priorities.map(\.title) == ["Finish a 10K without stopping", "Host Mum in March"]
        }

        print("a Life Aspiration")
        func goal(_ title: String) async throws -> Goal? { try await life().alignment.goals.first { $0.title == title } }
        try app.press("Alignment Zone")
        try app.press("A home people visit, 1 to fix")
        try app.press("Add a Goal")
        try app.type("Host twelve dinners", into: "Title")
        try app.type("2027-12-15", into: "Target")
        try app.press("Cooking")
        try app.press("Create")
        try app.see("Goal, Not started, target 15 Dec")
        try check(try await goal("Host twelve dinners")?.topics.count == 1, "the Goal to have its Topic")
        try check(try await goal("Host twelve dinners")?.createdOn == today, "the Goal to begin today")
        try app.press("Activate, Host twelve dinners")
        try app.see("Goal, Active, target 15 Dec")
        try app.press("Edit, Host twelve dinners")
        try app.type("Host ten dinners", into: "Title")
        try app.press("Life Aspiration")
        try app.press("Money without worry")
        try shoot(app, "goal-edit")
        try app.press("Save")
        try await stored("the Goal under another Life Aspiration") {
            let life = try await life()
            return life.alignment.goals.first { $0.title == "Host ten dinners" }
                .flatMap(life.alignment.aspiration(of:))?.title == "Money without worry"
        }
        // It is still open and selected, under its new Life Aspiration.
        try app.press("Goal Six months of savings, Active")
        try app.press("Goal Host ten dinners, Active")
        try app.press("Edit, Host ten dinners")
        try app.type("Host twelve dinners", into: "Title")
        try app.press("Life Aspiration")
        try app.press("A home people visit")
        try app.press("Save")
        // With nothing under it, that is what comes next, so it is no menu away.
        try app.press("Add a Project, Host twelve dinners")
        try app.type("Fix the long table", into: "Title")
        try app.enter("2027-02-20", into: "Target")
        try app.press("Project Fix the long table")
        try app.press("Activate, Fix the long table")
        try app.press("Goal Host twelve dinners, Active")
        try app.press("More for Host twelve dinners")
        try app.press("Add a Routine")
        try app.enter("Invite someone", into: "Title")
        try app.press("Add Invite someone today")
        try app.see("Added for today")
        try shoot(app, "aspiration-new")
        try app.press("Routine Invite someone")
        try app.see("Routine, Active, added by hand")
        try app.press("Edit, Invite someone")
        try app.press("Friday")
        try app.press("Saturday")
        try app.see("It comes on your list by itself: Fri, Sat.")
        try shoot(app, "routine-form")
        try app.press("Save")
        try app.see("Routine, Active, Fri, Sat")
        try app.press("Goal Host twelve dinners, Active")
        try app.press("More for Host twelve dinners")
        try app.press("Add a Routine")
        try app.type("Set the table", into: "Title")
        try app.press("Thursday")
        try app.press("Friday")
        try app.press("Create")
        try await stored("the Routine on today’s list by itself") {
            try await action("Set the table").map { $0.doDate == today && !$0.isExpected } == true
        }
        try app.press("Goal Host twelve dinners, Active")
        try app.press("More for Host twelve dinners")
        try app.press("Add a Routine")
        try app.type("Pay the cook", into: "Title")
        try app.press("Every month")
        try app.see("It comes on your list by itself: every month on day 1.")
        try app.press("Day 30")
        try app.see("It comes on your list by itself: every month on day 30, or its last day.")
        try shoot(app, "routine-form-month")
        try app.press("Create")
        try app.press("Routine Pay the cook")
        try app.see("Routine, Active, every month on day 30, or its last day")
        try app.press("Edit, Pay the cook")
        try app.see("It comes on your list by itself: every month on day 30, or its last day.")
        try app.press("Day 29")
        try app.press("Save")
        try app.see("Routine, Active, every month on day 29, or its last day")
        try app.press("Day")
        try app.see("Set the table, P2, serves Host twelve dinners")
        try app.press("Day after")
        try app.see("Invite someone, P2, serves Host twelve dinners")
        try app.see("Pay the cook, P2, serves Host twelve dinners")
        try check(try !app.isEnabled("Complete Invite someone"), "a coming Routine to wait for its day")
        try shoot(app, "day-routines")
        try app.press("DuoCycle")
        // No “Nothing planned after …” follows the title.
        try app.see("Host twelve dinners")
        try shoot(app, "duocycle-routines")
        try app.press("Alignment Zone")
        try shoot(app, "aspiration-routines")
        try app.press("Add an Action to Fix the long table")
        try app.enter("Buy wood glue", into: "New Action")
        try app.see("Buy wood glue, P2, serves Host twelve dinners")
        try check(try await life().gaps.contains { $0.title == "A home people visit" } == false, "nothing left to fix there")

        print("a Routine that serves no Goal")
        let bins = "Take the bins out", moreBins = "Take the bins and glass out"
        func routine(_ title: String) async throws -> Routine? { try await life().alignment.routines.first { $0.title == title } }
        try app.press("Alignment Zone")
        try app.press("Overview")
        try app.see("Upkeep, 0")
        try app.press("New Routine")
        try app.type(bins, into: "Title")
        try app.see("Optional. Without one, it is under Upkeep, such as a chore.")
        try app.press("Thursday")
        try app.press("Friday")
        try shoot(app, "upkeep-form")
        try app.press("Create")
        try await stored("it without a Goal") { try await routine(bins).map { $0.goal == nil } == true }
        try app.see("Upkeep, 1")
        try app.see("Added for today")
        try app.see("Thu, Fri")
        try app.press("Edit, \(bins)")
        try app.type(moreBins, into: "Title")
        try app.press("Friday")
        try app.press("Save")
        try await stored("the edit") { try await routine(moreBins)?.days == .weekly(Weekdays(iso: [4])) }
        try app.press("Pause, \(moreBins)")
        try app.see("Paused")
        try app.press("Resume, \(moreBins)")
        try app.press("Drop, \(moreBins)")
        try app.see("Dropped, with 1 Action")
        try await stored("its Action as dropped") { try await action(bins)?.droppedOn == today }
        try app.see("Resume, \(moreBins)")
        try shoot(app, "upkeep-dropped")
        try app.press("Undo")
        try await stored("both as they were") {
            let isBack = try await routine(moreBins)?.isActive == true
            return try await action(bins)?.isOpen == true && isBack
        }
        try app.see("Added for today")
        try app.press("New Routine")
        try app.type("Oil the long table", into: "Title")
        try app.press("Goal")
        try app.press("Host twelve dinners")
        try app.gone("Optional. Without one, it is under Upkeep, such as a chore.")
        try app.press("Create")
        try await stored("one for the chosen Goal") {
            let life = try await life(), oil = life.alignment.routines.first { $0.title == "Oil the long table" }
            return life.alignment.goal(oil?.goal)?.title == "Host twelve dinners"
        }
        try app.see("Upkeep, 1")
        try shoot(app, "upkeep-overview")
        try app.press("Day")
        try app.see("\(bins), P2")
        try app.press("Week")
        try app.press("Next week")
        try app.see("25–31 January")
        try app.press("Next week")
        try app.see("\(moreBins), planned for Thursday, 4 February")
        try app.see("Upkeep, Not linked to a Goal, 1 planned")
        try shoot(app, "upkeep-week")
        try app.press("Previous week")
        try app.see("25–31 January")
        try app.press("Previous week")

        print("Purpose")
        try app.press("Alignment Zone")
        try app.press("Overview")
        try app.press("Edit Purpose and Pillars")
        try app.press("Add Pillar")
        try app.type("health", into: "Pillar 5")
        try app.see("Already a Pillar")
        try app.type("Curiosity", into: "Pillar 5")
        try app.press("Save")
        try await stored("the Pillar") { try await repository.pillars().pillars.last == "Curiosity" }

        print("Guiding Principles")
        let page = "Tell the truth, early and kindly.\n\nHealth first:\n- Sleep before work.\n- Move every day."
        let area = "AXTextArea", principles = "Guiding Principles"
        try app.press(principles)
        try app.see("What do you live by?")
        try app.press("Write your Guiding Principles")
        try app.type(page, into: principles, role: area)
        app.key(53)
        try app.press("Keep editing")
        try app.press("Save")
        try app.see("Tell the truth, early and kindly.")
        try app.see("Sleep before work.")
        try await stored("the page with its paragraphs") { try await repository.guidingPrinciples().text == page }
        try shoot(app, "principles")
        try app.press("Back to Overview")
        try app.press("Focus Zone")
        try app.press(principles)
        try app.see("Move every day.")
        try app.press("Edit Guiding Principles")
        try shoot(app, "principles-edit")
        try app.type("", into: principles, role: area)
        for key: CGKeyCode in [27, 27, 27, 49, 27, 27, 49] { app.key(key) }
        try app.wait("the hyphens") { try app.text(in: principles, role: area).count >= 5 }
        try await Task.sleep(for: .milliseconds(500))
        try check(try app.text(in: principles, role: area) == "--- -- ", "hyphens to stay hyphens, as a table needs them")
        let written = try await repository.guidingPrinciples()
        try await repository.save(GuidingPrinciples(text: "From elsewhere.", version: written.version))
        try app.type(page + "\n\nMine.", into: principles, role: area)
        try app.press("Save")
        try app.see("Someone else changed this page, so the change was not saved.")
        try check(try app.text(in: principles, role: area).hasSuffix("Mine."), "what was typed to be there still")
        try app.press("Cancel")
        try app.press("Reload")
        try app.see("From elsewhere.")
        try await markdown(app)
        try app.press("Back to Day")
        try app.press("Alignment Zone")
        try app.see("Life Aspirations, 4")

        print("Year")
        try app.press("Year")
        try app.see("3 of 3, priorities achieved, in 1 DuoCycle")
        try app.press("Edit the DuoCycle from 1 Mar")
        try app.enter("Host Mum in May", into: "Priority 2")
        try await stored("the change made from Year") {
            try await life().nextDuoCycle?.priorities.last?.title == "Host Mum in May"
        }
        try app.gone("Edit DuoCycle")

        print("the DuoCycles after the next one")
        func planned() async throws -> [String] { try await life().plannedDuoCycles.map(\.start.iso) }
        try app.press("Plan a DuoCycle from 21 Jun")
        try app.see("Monday, 21 June")
        try shoot(app, "year-plan-cycle")
        try app.enter("Swim before breakfast", into: "Priority 1")
        try await stored("the one planned from Year") { try await planned() == ["2027-03-01", "2027-06-21"] }
        try app.see("DuoCycles, 3 more fit this year")
        try app.see("Edit the DuoCycle from 21 Jun")
        try app.see("Plan a DuoCycle from 26 Apr")
        try shoot(app, "year-planned-cycles")
        try app.press("DuoCycle")
        try app.press("Plan another DuoCycle")
        try app.see("Monday, 16 August")
        try app.enter("2027-04-19", into: "Starts")
        try app.see("This overlaps the DuoCycle of 1 Mar – 25 Apr.")
        try app.press("Cancel")
        try shoot(app, "duocycle-plan-another")

        print("a planned DuoCycle moves and goes")
        try app.press("Edit the next DuoCycle")
        try app.enter("8 March", into: "Starts")
        try app.gone("Edit DuoCycle")
        try app.see("The next DuoCycle starts on Monday, 8 March.")
        try await stored("the later start") { try await planned() == ["2027-03-08", "2027-06-21"] }
        try app.press("Year")
        try app.press("Edit the DuoCycle from 21 Jun")
        try app.see("Remove")
        try shoot(app, "duocycle-edit")
        try app.press("Remove")
        try app.see("Removed the DuoCycle from 21 Jun")
        try await stored("one DuoCycle less") { try await planned() == ["2027-03-08"] }
        try shoot(app, "year-removed-cycle")
        try app.press("Undo")
        try app.see("Edit the DuoCycle from 21 Jun")
        try await stored("the DuoCycle again") {
            try await life().plannedDuoCycles.last?.priorities.map(\.title) == ["Swim before breakfast"]
        }
        try app.press("Year")
        try app.press("Open annual review")
        try app.type("Rest is work too.", into: "Lessons", role: "AXTextArea")
        try app.press("Back to Year")
        try await stored("the lessons on leaving the screen") {
            try await repository.year(2027, in: life()).review.lessons == "Rest is work too."
        }
        try app.press("Show 2026")
        try app.see("DuoCycles, 0 in 2026")
        try app.see("2026, is over")
        try check(!app.names().contains { $0.contains("priorities achieved") }, "no count of priorities in a year without a DuoCycle")
        try shoot(app, "last-year")
        try app.press("Show 2027")
        try app.press("Show 2028")
        try app.see("2028")
        try shoot(app, "next-year")

        print("Trackers")
        func names() async throws -> [String] { try await life().activeTrackers.map(\.name) }
        try app.press("Week")
        try app.see("18–24 January")
        try app.press("Back to this week")
        try app.press("Sleep, 7.0 h")
        try app.see("Sleep, week of 4 Jan 6.7 h, week of 11 Jan 7.0 h, week of 18 Jan 7.1 h, week of 25 Jan 7.0 h")
        try shoot(app, "tracker-weeks")
        try app.press("Move Sleep down")
        try await stored("the order") { try await names() == ["Energy", "Sleep", "Ran", "Deep work"] }
        try app.press("Move Deep work up")
        try app.press("Move Deep work up")
        try await stored("both moves") { try await names() == ["Energy", "Deep work", "Sleep", "Ran"] }
        try app.press("Move Deep work down")
        try app.press("Move Deep work down")
        try await stored("both moves back") { try await names() == ["Energy", "Sleep", "Ran", "Deep work"] }
        try app.press("Rename Ran")
        try app.enter("Moved", into: "Name of Ran")
        try await stored("the name") { try await names().contains("Moved") }
        try app.press("Archive Energy")
        try await stored("it as archived") { try await names() == ["Sleep", "Moved", "Deep work"] }
        try app.press("Restore Energy")
        try await stored("it as active") { try await names() == ["Sleep", "Moved", "Deep work", "Energy"] }
        try app.type("Water", into: "Tracker name")
        try app.press("Decimals 0")
        try app.enter("glasses", into: "Unit")
        try await stored("the new Tracker") {
            try await life().trackers.first { $0.name == "Water" }?.kind == .number(unit: "glasses", decimals: 0)
        }

        print("Knowledge")
        func bit(_ title: String) async throws -> NeuroBit? {
            try await repository.knowledge().neuroBits.first { $0.title == title }
        }
        try app.press("Knowledge")
        try app.enter("Gardening", into: "New Topic")
        try app.enter("What grows on a balcony", into: "Description")
        try app.press("Topic Gardening")
        try app.press("Link a Goal to Gardening")
        try app.press("Host twelve dinners")
        try app.see("Host twelve dinners, Active")
        try app.enter("Herbs in pots", into: "New NeuroBit in Gardening")
        try app.press("Create")
        try await stored("the NeuroBit with its Topic") { try await bit("Herbs in pots")?.topics.count == 1 }
        try app.gone("New NeuroBit")
        try app.press("Herbs in pots")
        try app.press("Start Herbs in pots")
        try app.press("Complete Herbs in pots")
        try app.press("Rate 4 of 5")
        try await stored("its rating") { try await bit("Herbs in pots")?.kind == .media(.completed, rating: 4) }
        try app.press("Show Notes")
        try app.see("Menus for eight people")
        try shoot(app, "notes")

        try app.press("People")
        try app.press("Person Lena Fischer")
        try app.enter("Lent me the wide lens.", into: "What you talked about")
        try app.press("Interaction 28 Jan")
        try app.type("2027-01-27", into: "Edited date")
        try app.press("Save interaction")
        try app.press("Interaction 27 Jan")
        try await stored("the interaction on its new day") {
            let data = try await repository.knowledge()
            let lena = data.people.first { $0.name == "Lena Fischer" }!
            return data.interactions(with: lena.id).map(\.on) == [today.adding(-1)]
        }
        try app.press("Remembrance")
        try app.press("Unmark Maya Chen")
        try await stored("it as unmarked") { try await life().notables.contains { $0.title == "Maya Chen" } == false }
        try app.press("Undo unmark")
        try await stored("it as marked again") { try await life().notables.contains { $0.title == "Maya Chen" } }

        print("someone else changes the same review")
        try app.press("Week")
        try app.see("25–31 January")
        var other = try await review()
        other.toggle(.priorities)
        try await repository.save(other)
        try app.press("Check Projects with no next Action")
        try app.see("Someone else changed this review, so the change was not saved.")
        try shoot(app, "changed-elsewhere")
        try app.press("Reload")
        try app.gone("Someone else changed this review, so the change was not saved.")
        try app.see("4 of 5")

        print("the server goes away and comes back")
        try app.press("Focus Zone")
        try app.see("Backlog, 1")
        server.stop()
        let bar = "Server unreachable."
        try app.see(bar)
        try shoot(app, "offline")
        try check(try !app.isEnabled("Complete Fix the sign-up email"), "nothing to be savable without the server")
        try server.start()
        try app.gone(bar)
        try app.wait("saving to work again") { try app.isEnabled("Complete Fix the sign-up email") }
        print("  ok: the bar went away after the restart")
    }
}
