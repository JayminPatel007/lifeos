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
        let app = try open()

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
