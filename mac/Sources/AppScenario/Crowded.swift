import AppDriving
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
    }
}
