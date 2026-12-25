import AppDriving
import CoreGraphics
import LifeOSDomain

/// More of everything than the design draws.
extension Scenario {
    func crowded() async throws {
        try await seed(repository, today: today)
        let last = "Friends I see more than once a year"
        for title in ["Curious at every age", "A garden that feeds us", "Music in the house", "Good with my hands", last] {
            try await repository.create(LifeAspiration(id: RecordID(), title: title, isActive: true))
        }
        let beta = try await life().alignment.projects.first { $0.title == "Open the beta" }!
        for number in 1...200 {
            try await repository.create(
                Action(
                    title: try Title("Answer tester \(number + 100)"), doDate: today, priority: .p3, link: .project(beta.id)))
        }
        let next = "Ask the printer for a new quote on the cards"
        var made: [RecordID<Project>] = []
        for (title, late, status) in [
            ("Print the cards", 10, Project.Status.active), ("Pick a launch date", 9, .active), ("Rent a stand", 8, .planned),
            ("Thank the testers", -2, .active),
        ] {
            let project = Project(id: RecordID(), goal: beta.goal, title: title, target: today.adding(-late), status: .planned)
            try await repository.create(project)
            if status == .active { try await repository.set(.active, of: project.id) }
            made.append(project.id)
        }
        try await repository.create(Action(title: try Title(next), doDate: today, priority: .p2, link: .project(made[0])))
        try await repository.create(
            Action(title: try Title("Write to each tester"), doDate: today, priority: .p2, link: .project(made[3])))
        let app = try open()

        print("two hundred Actions in a day")
        func row(_ number: Int) -> String { "Answer tester \(number), P3, serves Open Fieldnote to customers" }
        try app.see(row(101))
        try check(!app.isShowing(row(300)), "a row far out of sight not to be drawn")
        try app.press(row(101))
        for _ in 0..<40 { app.key(125) }
        try app.wait("the selected row to come into sight") { try app.isInSight(row(141)) && app.isSelected(row(141)) }
        try shoot(app, "crowded-day")
        for _ in 0..<3 { try app.scroll(.down, area: nil) }
        try app.gone(row(141))
        app.key(36)
        try app.see("Title of Answer tester 141")
        try shoot(app, "crowded-day-menu")
        try app.enter("tomorrow", into: "Move to date")
        try await stored("the Action on its new day") {
            try await life().actions.first { $0.title.text == "Answer tester 141" }?.doDate == today.adding(1)
        }

        app.key(53)
        print("two hundred Actions in a week")
        try app.press("Week")
        func chip(_ number: Int) -> String { "Answer tester \(number), planned for Thursday, 28 January" }
        try app.see(chip(101))
        try check(!app.isShowing(chip(300)), "a chip far out of sight not to be drawn")
        try shoot(app, "crowded-week")
        for _ in 0..<20 {
            if try app.isInSight(chip(300)) { break }
            try app.scroll(.down, area: nil)
            try await Task.sleep(for: .milliseconds(200))
        }
        try check(try app.isInSight(chip(300)), "the last chip to come into sight")
        try app.gone(chip(101))
        try shoot(app, "crowded-week-end")
        try app.press(chip(300))
        try app.see(row(101))

        app.key(53)
        app.key(3, .maskCommand)
        try app.type("e", into: "Search")
        try app.see("Found, 299")
        try shoot(app, "crowded-search")
        try app.type("tester 290", into: "Search")
        try app.press("Answer tester 290, Action, today")
        try app.wait("the row that was found to come into sight") { try app.isInSight(row(290)) && app.isSelected(row(290)) }

        print("nine Life Aspirations")
        try app.press("Alignment Zone")
        try app.see("Pillars")
        try check(try !app.isInSight("\(last), 1 to fix"), "the last tab to be past the edge")
        try shoot(app, "crowded-tabs")
        try app.press("All 9 Life Aspirations")
        try shoot(app, "crowded-tabs-all")
        try app.press(last)
        try app.see("What would make “\(last)” truer by the end of the year?")
        try app.wait("its tab to be in sight") { try app.isInSight("\(last), 1 to fix") }
        try shoot(app, "crowded-tabs-last")

        print("a late Project, and which Action is next")
        try app.press("Work I would show my kids, 1 to fix")
        for (title, date) in [
            (next, "Due 18 Jan, 10 days late"), ("No next Action", "Due 19 Jan, 9 days late"), ("Write to each tester", "30 Jan"),
        ] {
            let (left, right) = (try app.area(of: title, role: "AXStaticText"), try app.area(of: date, role: "AXStaticText"))
            try check(left.maxX < right.minX, "\(date) to come after \(title)")
            if title == next { try check(left.width > 230, "all of the next Action, not \(left.width) points") }
        }
        try shoot(app, "crowded-late")

        try await yearLabels(app)
    }

    private func yearLabels(_ app: AppDriver) async throws {
        print("the label of every Goal in a year")
        let health = try await life().alignment.aspirations.first { $0.title == "Health that lasts" }!
        func add(_ title: String, _ target: String, _ status: Goal.Status) async throws {
            let goal = Goal(
                id: RecordID(), aspiration: health.id, title: title, target: Day(iso: target)!, status: .notStarted,
                createdOn: Day(iso: "2026-01-01")!)
            try await repository.create(goal)
            try await repository.set(Goal.Status.active, of: goal.id)
            if status != .active { try await repository.set(status, of: goal.id) }
        }
        let completed = [
            ("Walk to work", "2026-01-10"), ("Give up sugar", "2026-06-30"), ("Run 5 km without stopping", "2026-10-31"),
            ("Know what the knee needs", "2026-12-15"), ("Sleep through the night", "2026-12-31"),
        ]
        for (title, target) in completed { try await add(title, target, .completed) }
        let long = "Do every exercise that the physiotherapist wrote down for the left knee, the right knee, and the back"
        try await add("\(long), and keep at it on the days when work runs late and the weather is bad", "2026-07-15", .completed)
        try await add("Climb with Ana", "2026-12-12", .active)
        try await add("Swim in the sea", "2027-12-20", .active)

        /// Each is beside its mark and off it, 9 points around the target.
        func checkLabels(_ app: AppDriver) throws {
            let edge = try app.area(of: "Open annual review").maxX
            let start = try app.names().first { $0.hasPrefix("Health that lasts, ") }.map { try app.area(of: $0).minX + 230 } ?? 0
            for (title, target) in completed {
                let day = CGFloat(Day(iso: "2026-01-01")!.days(until: Day(iso: target)!))
                let mark = start + day / 365 * (edge - start), label = try app.area(of: "\(title), Completed")
                let gap = max(label.minX - mark, mark - label.maxX) - 9
                try check((5...20).contains(gap) && label.maxX <= edge + 1, "“\(title)” beside its mark, \(Int(gap)) points away")
            }
        }
        try app.press("Year")
        try app.see("Swim in the sea, 20 Dec, after 5 more DuoCycles")
        try shoot(app, "crowded-year")
        try app.press("Show 2026")
        try app.see("2026, is over")
        try checkLabels(app)
        try shoot(app, "crowded-last-year")

        let december = try open(on: Day(iso: "2026-12-28")!)
        try december.press("Year")
        try december.see("Climb with Ana, Due 12 Dec, 16 days late")
        try checkLabels(december)
        try shoot(december, "crowded-december")
    }
}
