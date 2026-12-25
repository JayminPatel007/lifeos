import AppDriving
import CoreGraphics
import LifeOSDomain

/// Comes back after a day, and after three weeks: sorts out what was left, and
/// corrects what the past days say.
extension Scenario {
    func pastDays() async throws {
        try await seed(repository, today: today)
        let tuesday = today.adding(-2), wednesday = today.adding(-1)
        for title in ["Return the library books", "Descale the kettle", "Back up the laptop"] {
            try await repository.create(Action(title: try Title(title), doDate: tuesday, priority: .p3, link: .none))
        }
        var app = try open()
        func action(_ title: String) async throws -> Action? { try await life().actions.first { $0.title.text == title } }
        func day(_ day: Day) async throws -> DaySnapshot { try await repository.day(day, in: life()) }
        func overdue() async throws -> Int { try await life().overdue.count }
        func value(_ tracker: String, on date: Day) async throws -> TrackedValue? {
            let day = try await day(date)
            return day.life.trackers.first { $0.name == tracker }.flatMap { day.values[$0.id] }
        }
        func undo() { app.key(6, .maskCommand) }
        let anika = "Reply to Anika about the contract", insurance = "Renew car insurance"

        print("today first, then the Backlog")
        try app.see("Backlog, 5")
        let names = app.names()
        try check(names.firstIndex(of: "Today, 6")! < names.firstIndex(of: "Backlog, 5")!, "Today above the Backlog")
        try app.see("Open Fieldnote to customers, Work I would show my kids, 2 today, 1 overdue, 120 days to target")
        try shoot(app, "past-days-backlog")

        print("a success Action that was left open comes back with one press")
        try app.press("Star \(anika) for today")
        try app.see("Three is the most for one day.")
        try check(try await action(anika)?.doDate == wednesday, "a refused star to move nothing")
        try app.press("Star Call Mum about the March visit")
        try await stored("room for a star") { try await day(today).entry.success.count == 2 }
        try app.press("Star \(anika) for today")
        try await stored("it as a success Action of today") {
            guard let reply = try await action(anika) else { return false }
            return try await day(today).entry.isStarred(reply.id) && reply.doDate == today
        }
        try await stored("its star on the day it left too") { try await day(wednesday).entry.success.count == 3 }
        undo()
        try await stored("both as before") {
            let stars = try await day(today).entry.success.count
            return try await action(anika)?.doDate == wednesday && stars == 2
        }

        print("so does any other Action of the Backlog")
        try app.press("Star Descale the kettle for today")
        try await stored("it as a success Action of today") {
            guard let kettle = try await action("Descale the kettle") else { return false }
            return try await day(today).entry.isStarred(kettle.id) && kettle.doDate == today
        }
        try app.see("Backlog, 4")
        undo()
        try await stored("it in the Backlog again, without a star") {
            let stars = try await day(today).entry.success.count
            return try await action("Descale the kettle")?.doDate == tuesday && stars == 2
        }

        print("several of them, from the keyboard")
        let shift = CGEventFlags.maskShift, library = "Return the library books"
        func isOpen(_ titles: [String]) async throws -> Bool {
            try await life().actions.filter { titles.contains($0.title.text) && $0.isOpen }.count == titles.count
        }
        try app.press("\(insurance), Urgent")
        for _ in 1...2 { app.key(125, shift) }
        try app.see("3 selected")
        app.key(126, shift)
        try app.see("2 selected")
        let pair = try await life().actions.filter { action in
            try app.names().contains { $0.hasPrefix(action.title.text) && (try? app.isSelected($0)) == true }
        }.map(\.title.text)
        try check(pair.count == 2 && pair.contains(insurance), "each row to say that it is selected, not \(pair)")
        app.key(49)
        try app.see("2 done")
        try await stored("both as done") { try await !life().actions.contains { pair.contains($0.title.text) && $0.isOpen } }
        undo()
        try await stored("both as open on one ⌘Z") { try await isOpen(pair) }
        try app.see("2 selected")
        app.key(51)
        try app.see("Dropped 2")
        undo()
        try await stored("both again") { try await isOpen(pair) }
        app.key(36)
        try app.see("Move 2 to")
        try app.wait("the date to have the keyboard") { try app.isFocused("Move to date") }
        app.typeKeys("fri")
        try app.wait("the day it was read as") { app.names().contains { $0.hasPrefix("Friday, 29 January, ") } }
        app.key(36)
        try app.see("Moved 2 to tomorrow")
        try await stored("both as due tomorrow") { try await overdue() == 3 }
        undo()
        try await stored("both back") { try await overdue() == 5 }

        print("several of them, one by one")
        try app.press("\(insurance), Urgent")
        try app.gone("2 selected")
        try app.perform("Select too", on: "Call Mum about the March visit, P2")
        try app.see("2 selected")
        try app.perform("Select too", on: "\(library), P3")
        try app.see("3 selected")
        try shoot(app, "past-days-selected")
        try app.perform("Take out of the selection", on: "Call Mum about the March visit, P2")
        try app.see("2 selected")
        app.key(53)
        try app.gone("2 selected")

        print("End of day says what is still open, and moves it")
        let wasOpen = try await life().stillOpen(after: today).count, stars = try await day(today).entry.success
        try app.press("End of day")
        try app.see("\(wasOpen) still open")
        try shoot(app, "past-days-still-open")
        try app.press("Move all that are still open")
        try app.see("Move \(wasOpen) to")
        try app.press("Tomorrow")
        try app.see("Moved \(wasOpen) to tomorrow")
        try app.gone("\(wasOpen) still open")
        try await stored("nothing as left open") { try await life().stillOpen(after: today).isEmpty }
        try shoot(app, "past-days-nothing-open")
        undo()
        try app.see("\(wasOpen) still open")
        try await stored("all of it back, with its stars") { try await day(today).entry.success == stars }
        app.key(53)
        try app.gone("Long reflection")

        print("the whole Backlog moves at once")
        try app.press("Move all in the Backlog")
        try app.see("Move 5 to")
        let tomorrow = try await life().plannedCount(on: today.adding(1))
        try check(try app.value(of: "Tomorrow") == "\(tomorrow) planned", "how full tomorrow is")
        try check(try app.value(of: "Mon 1 Feb")?.hasSuffix(" planned") == true, "how full Monday is")
        app.typeKeys("tomorrow")
        try app.see("Friday, 29 January, \(tomorrow) planned")
        try shoot(app, "past-days-move-all")
        try app.press("Tomorrow")
        try app.see("Moved 5 to tomorrow")
        try await stored("no Backlog") { try await overdue() == 0 }
        try app.gone("Backlog, 5")
        undo()
        try await stored("all of it back on one ⌘Z") { try await overdue() == 5 }
        try app.see("Backlog, 5")
        try app.press("Move all in the Backlog")
        try app.press("Today")
        try await stored("all of it as due today") { try await overdue() == 0 }

        print("the day that they left keeps its score")
        try app.press("Day before")
        try app.see("Wednesday, 27 January")
        try app.see("A success if, 2 of 3 done")
        try app.see("Moved to 28 Jan")
        try shoot(app, "past-days-moved")

        print("what was done that day after all")
        try app.press("Complete \(anika)")
        try await stored("it as done on that day") { try await action(anika)?.completedOn == wednesday }
        try app.see("A success if, 3 of 3 done")
        undo()
        try await stored("it as open") { try await action(anika)?.isOpen == true }
        try app.see("A success if, 2 of 3 done")
        try app.press("Back to today")
        undo()
        try await stored("the Backlog again") { try await overdue() == 5 }
        try app.press("\(insurance), Urgent")
        try app.press("More for \(insurance)")
        try shoot(app, "past-days-done-on")
        try app.press("Done on 26 Jan")
        try await stored("the day it was done") { try await action(insurance)?.completedOn == tuesday }
        try app.see("Done on Tue 26 Jan")

        print("a forgotten value and a wrong one")
        try app.press("Day before")
        try app.enter("7.1", into: "Sleep")
        try await stored("the right number") { try await value("Sleep", on: wednesday) == .number("7.1") }
        try app.press("Energy 5")
        try await stored("another value") { try await value("Energy", on: wednesday) == .scale(5) }
        try app.enter("Priya signed up alone.", into: "Reflection")
        try await stored("the reflection of that day") {
            try await day(wednesday).entry.reflection == "Priya signed up alone."
        }
        try check(try await day(today).entry.reflection.isEmpty, "today to keep its own")
        try app.press("End of day")
        try app.see("How did the day go?")
        try shoot(app, "past-days-end-of-day")

        print("Week leads to the day that a value is of")
        try app.press("Week")
        try app.see("3 overdue")
        try shoot(app, "past-days-week")
        try app.press("Sleep, Monday, 25 January, 6.8 h")
        try app.see("Monday, 25 January")
        try app.enter("6.5", into: "Sleep")
        try await stored("the corrected number") { try await value("Sleep", on: today.monday) == .number("6.5") }
        app.quit()

        print("what cannot move stays")
        let strength = try await life().alignment.routines.first { $0.title == "Strength session" }!.id
        for day in [wednesday, today] { try await repository.addToday(strength, today: day) }
        app = try open()
        try app.see("Backlog, 5")
        try app.press("Move all in the Backlog")
        try app.press("Today")
        try app.see("Moved 4 to today")
        try await stored("the one left") { try await life().overdue.map(\.title.text) == ["Strength session"] }
        try app.see("1 stays, because its Routine has an Action that day.")
        try shoot(app, "past-days-one-stayed")
        app.quit()

        print("a day of last summer, by its date")
        let july = Day(iso: "2026-07-18")!, tent = Action(title: try Title("Borrow the big tent"), doDate: july, priority: .p2)
        try await repository.create(tent)
        try await repository.complete(tent.id, on: july)
        var summer = try await day(july).entry
        summer.reflect("Slept under the stars.")
        _ = try await repository.save(summer)
        app = try open()
        try app.press("Thursday, 28 January")
        try app.enter("31 feb", into: "Go to date")
        try app.see("February has no 31st.")
        try app.type("18 July", into: "Go to date")
        try app.see("Saturday, 18 July 2026")
        try app.see("Sunday, 18 July 2027")
        try shoot(app, "past-days-go-to")
        app.key(36)
        try app.gone("Go to date")
        try app.see("Borrow the big tent, P2")
        try app.wait("what was written that day") { try app.text(in: "Reflection") == "Slept under the stars." }
        try shoot(app, "past-days-last-summer")

        print("Week comes back to where it was left")
        try app.press("Week")
        try app.see("13–19 July 2026")
        try app.see("Back to this week")
        try shoot(app, "past-days-last-summer-week")
        try app.press("Knowledge")
        try app.press("Day")
        try app.see("Thursday, 28 January")
        try app.press("Week")
        try app.press("13–19 July 2026")
        try app.enter("last tuesday", into: "Go to date")
        try app.see("18–24 January")
        try app.press("Back to this week")
        try app.see("25–31 January")
        try app.gone("Back to this week")
        app.quit()

        print("after three weeks")
        app = try open(on: today.adding(21))
        try app.see("Thursday, 18 February")
        try shoot(app, "past-days-three-weeks")
        try app.press("Week")
        try app.see("This week")
        try check(!app.names().contains { $0.contains("0 done") || $0.contains("0 of") }, "no counts of nothing")
        try shoot(app, "past-days-three-weeks-week")

        print("the DuoCycles that are over")
        let goals = try await life().alignment.goals
        func past(_ start: String, _ priorities: [DuoCycle.Priority]) async throws {
            try await repository.create(DuoCycle(start: Day(iso: start)!, priorities: priorities))
        }
        try await past("2026-07-06", [.init(title: "A month without a deadline", isAchieved: true)])
        try await past(
            "2026-09-07",
            [
                .init(title: "Run 5 km without stopping", goal: goals.first { $0.title.hasPrefix("Run a 10K") }?.id, isAchieved: true),
                .init(title: "Call Mum every Sunday"), .init(title: "Three months of savings, with nothing taken out of it"),
            ])
        let trackers = try await life().trackers
        func record(_ tracker: String, _ from: String, _ values: [TrackedValue]) async throws {
            for (offset, value) in values.enumerated() {
                try await repository.record(
                    value, for: trackers.first { $0.name == tracker }!.id, on: Day(iso: from)!.adding(offset), today: today)
            }
        }
        try await record("Ran", "2026-03-30", [.yesNo(false), .yesNo(true)])
        try await record("Ran", "2026-10-01", (0..<9).map { .yesNo($0 % 3 == 0) })
        try await record("Sleep", "2026-10-01", (0..<9).map { .number($0 < 5 ? "7" : "6.5") })
        // Dropped in 2026, although its target is a year later.
        let fieldnote = goals.first { $0.title == "Open Fieldnote to customers" }!
        let newsletter = Goal(
            id: RecordID(), aspiration: fieldnote.aspiration, title: "Send a weekly newsletter", target: Day(iso: "2027-09-30")!,
            status: .notStarted, createdOn: Day(iso: "2026-06-01")!)
        try await repository.create(newsletter)
        try await repository.drop(newsletter.id, on: Day(iso: "2026-11-02")!)
        try app.press("Year")
        try app.press("Show 2026")
        try app.see("DuoCycles, 2 in 2026")
        try app.press("DuoCycle from 7 Sep, 1 of 3 achieved")
        try app.see("7 Sep – 1 Nov")
        try app.see("Call Mum every Sunday")
        try shoot(app, "past-cycle")
        // It can turn out better than the last day showed.
        try app.press("Mark Call Mum every Sunday achieved")
        try app.see("2 of 3 achieved")
        try await stored("the priority as achieved") { try await life().pastDuoCycles.last?.achieved == 2 }
        try app.press("Earlier DuoCycle")
        try app.see("A month without a deadline")
        try app.see("6 Jul – 30 Aug")
        app.key(53)
        try app.gone("A month without a deadline")
        try app.press("Open annual review")
        try app.press("7 Sep – 1 Nov, 2 of 3 achieved")
        try app.see("Call Mum every Sunday")
        try shoot(app, "past-cycle-annual")

        print("the review of a DuoCycle that is over")
        let field = "DuoCycle review", area = "AXTextArea", autumn = Day(iso: "2026-09-07")!
        func reviewed() async throws -> DuoCycleReview {
            let life = try await life()
            return life.review(of: life.duoCycles.first { $0.start == autumn }!.id)
        }
        let first = "Three runs a week was too many.\n\nCall first, then run."
        try app.type(first, into: field, role: area)
        try app.press("Earlier DuoCycle")
        try app.see("A month without a deadline")
        try app.wait("its own review, still empty") { try app.text(in: field, role: area).isEmpty }
        try await stored("what was typed before it turned") { try await reviewed().notes == first }
        try app.press("Later DuoCycle")
        try app.see("Call Mum every Sunday")
        try app.wait("the text to be back") { try app.text(in: field, role: area) == first }
        let second = first + " Two is enough."
        try app.type(second, into: field, role: area)
        app.key(53)
        try app.gone("Call Mum every Sunday")
        try await stored("what was typed before it closed") { try await reviewed().notes == second }
        try app.see(second)
        try app.press("7 Sep – 1 Nov, 2 of 3 achieved")
        try app.press("Complete DuoCycle review")
        try app.see("Reopen DuoCycle review")
        try await stored("the review as complete") { try await reviewed().isComplete }
        try shoot(app, "past-cycle-review")
        try app.press("Reopen DuoCycle review")
        try app.see("Complete DuoCycle review")
        try await stored("the review as open") { try await !reviewed().isComplete }
        app.key(53)
        try app.gone("Call Mum every Sunday")
        try shoot(app, "past-cycle-review-annual")
        try app.press("Knowledge")
        try app.type("too many", into: "Search")
        try app.press("DuoCycle review, From 7 Sep")
        try app.see("Call Mum every Sunday")
        try app.wait("the review") { try app.text(in: field, role: area) == second }
        try shoot(app, "past-cycle-found")
        app.key(53)
        try app.press("Year")
        try app.press("Show 2026")
        try app.press("Open annual review")
        try app.see("Goals dropped, 1")
        try app.see("Send a weekly newsletter")
        print("what a month of a Tracker is from")
        try app.see("March, 1 of 2 days")
        try app.see("October, 3 of 9 days")
        try app.see("October, 6.8 h, average of 9 days")
        try check(!app.names().contains { $0.hasSuffix("nothing recorded") }, "no words for a month without a value")
        try shoot(app, "annual-months")
        print("the Trackers of the DuoCycles that are over")
        try app.press("Day")
        try app.press("End of day")
        try app.press("Edit Trackers")
        try app.see("This DuoCycle, average of each week")
        try check(!app.isEnabled("Later DuoCycle"), "nothing after the present")
        try app.press("Earlier DuoCycle")
        try app.see("DuoCycle of 7 Sep – 1 Nov, average of each week")
        try app.see("Sleep, week of 28 Sep 7.0 h, week of 5 Oct 6.6 h")
        try shoot(app, "past-cycle-trackers")
        try app.press("Earlier DuoCycle")
        try app.see("Nothing recorded in these weeks.")
        try check(!app.isEnabled("Earlier DuoCycle"), "nothing before the first")
        try app.press("Later DuoCycle")
        try app.press("Later DuoCycle")
        try app.see("This DuoCycle, average of each week")
        try app.press("DuoCycle")
        try app.press("Last DuoCycle")
        try app.see("7 Sep – 1 Nov")
        try shoot(app, "past-cycle-back")
        try app.press("Open Run a 10K under 60 minutes")
        try app.see("Goal, Active, target 30 Jun")
    }
}
