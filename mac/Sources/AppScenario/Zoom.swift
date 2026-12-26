import AppDriving
import CoreGraphics
import LifeOSDomain

/// Everything at the largest size, in the smallest window that it allows, with nothing cut off.
extension Scenario {
    func zoom() async throws {
        try await seed(repository, today: today)
        let past = DuoCycle(
            start: Day(iso: "2026-11-09")!,
            priorities: [
                .init(title: "Run 5 km without stopping", isAchieved: true), .init(title: "Call Mum every Sunday"),
                .init(title: "Three months of savings, with nothing taken out of it"),
            ])
        try await repository.create(past)
        var app = try open("light")

        print("the keys")
        try app.see("6 of 13 serve a Goal")
        let actual = try app.height(of: "End of day")
        func size(_ percent: Int, _ way: String) throws {
            try app.wait("\(way) to show \(percent)%") {
                abs(try app.height(of: "End of day") / actual - CGFloat(percent) / 100) < 0.03
            }
            print("  ok: \(way) shows \(percent)%")
        }
        app.key(24, .maskCommand)
        try size(110, "⌘=")
        app.key(24, [.maskCommand, .maskShift])
        try size(120, "⌘+")
        try shoot(app, "zoom-120")
        app.key(27, .maskCommand)
        try size(110, "⌘−")
        app.key(29, .maskCommand)
        try size(100, "⌘0")
        app.key(27, .maskCommand)
        try size(100, "⌘− at the actual size")
        app.quit()

        app = try open("light", zoom: 200)
        try app.see("6 of 13 serve a Goal")
        try app.resize(to: CGSize(width: 100, height: 100))
        // All of it is worth a look before anything is fixed, so this fails at the end.
        var cut: [String] = []
        func look(_ name: String) throws {
            try shoot(app, "zoom-\(name)")
            let here = try app.cutOff().map { "“\($0)” in \(name)" }
            here.forEach { print("  cut off: \($0)") }
            cut += here
        }
        print("Day")
        try app.press("Finish the pricing page draft, P1, serves Open Fieldnote to customers")
        try look("day")
        try app.press("More for Finish the pricing page draft")
        try app.see("1 of 5")
        try look("menu")
        try app.press("Project of Finish the pricing page draft")
        try app.see("No project")
        try look("menu-project")
        app.key(53)
        try app.press("Mark notable…")
        try app.see("Joins 2027’s Remembrance.")
        try look("notable")
        try app.press("Cancel")
        try app.press("End of day")
        try app.see("Values save as you go")
        try look("eod")
        try app.press("Done")
        try app.press("Day before")
        try app.see("Back to today")
        try look("past-day")
        try app.press("Back to today")

        print("Cycles")
        try app.press("Week")
        try app.see("25–31 January")
        try look("week")
        try app.press("Open review")
        try app.see("What you wrote")
        try look("review")
        try app.type("Fewer calls.", into: "Weekly notes", role: "AXTextArea")
        try app.press("Close weekly review")
        try app.see("Notes, 3 reflections")
        try look("week-footer")
        try app.press("DuoCycle")
        try app.see("Weekly reviews, 3 of 8")
        try look("duocycle")
        try app.press("Last DuoCycle")
        try app.type("Three runs a week was too many.\n\nTwo is enough.", into: "DuoCycle review", role: "AXTextArea")
        app.key(1, .maskCommand)
        try app.see("Saved")
        try look("past-cycle")
        app.key(53)
        try app.press("Plan the next DuoCycle")
        try app.see("New DuoCycle")
        try look("duonew")
        try app.press("Cancel")
        try app.press("Year")
        try app.see("DuoCycles, 5 more fit this year")
        try look("year")
        try app.press("Open annual review")
        try app.see("46, Actions completed")
        try look("annual")

        print("Alignment Zone")
        try app.press("Alignment Zone")
        try app.see("Pillars")
        try look("overview")
        try app.press("Edit Purpose and Pillars")
        try app.see("Two to six work best.")
        for _ in 0..<2 { try app.press("Add Pillar") }
        try look("purpose")
        try app.press("Cancel")
        try app.press("Guiding Principles")
        try app.press("Write your Guiding Principles")
        try app.type(
            Array(repeating: "Tell the truth, early and kindly, also when it costs something.", count: 30).joined(separator: "\n\n"),
            into: "Guiding Principles", role: "AXTextArea")
        try look("principles-edit")
        try app.press("Save")
        try app.see("Edit Guiding Principles")
        try look("principles")
        try app.press("Back to Overview")
        try app.press("Health that lasts, 2 to fix")
        try app.press("Goal Run a 10K under 60 minutes, Active")
        try app.see("Goal, Active, target 30 Jun")
        try look("aspiration")
        try app.press("Add a Goal")
        try app.see("New Goal")
        try look("goalnew")
        try app.press("Cancel")

        print("Knowledge")
        try app.press("Knowledge")
        try app.see("Feeding a Goal")
        try look("topics")
        try app.press("Topic Running, feeds Run a 10K under 60 minutes")
        try app.see("What you know")
        try look("topic")
        try app.press("NeuroBits")
        try app.press("Why my knee flares up")
        try look("bits")
        try app.press("New NeuroBit")
        try app.see("Media is a video, podcast, course or book. The kind cannot change later.")
        try look("bitnew")
        try app.press("Cancel")
        try app.press("People")
        try app.press("Person Priya Nair")
        try look("people")
        try app.press("Remembrance")
        try app.see("By kind")
        try look("remember")
        try app.press("Focus Zone")
        try app.press("End of day")
        try app.press("Edit Trackers")
        try app.see("Tracker name")
        try look("trackers")
        try check(cut.isEmpty, "nothing to be cut off")
    }
}
