import AppDriving

/// Starts with nothing, as a new user does, and builds a small life by hand.
extension Scenario {
    func firstUse() async throws {
        let app = try open()
        print("nothing yet")
        try app.see("Nothing planned for today")
        try shoot(app, "empty")
        for (tab, words, name) in [
            ("Week", "No active Goals yet", "week-empty"), ("DuoCycle", "Nothing is steering these weeks", "nocycle"),
            ("Year", "DuoCycles, 5 more fit this year", "year-empty"), ("Knowledge", "No Topics yet", "topics-empty"),
            ("NeuroBits", "No NeuroBits yet", "bits-empty"),
            ("People", "No people yet", "people-empty"), ("Remembrance", "Nothing marked Notable in 2027.", "remember-empty"),
        ] {
            try app.press(tab)
            try app.see(words)
            try shoot(app, name)
        }

        try app.press("NeuroBits")
        try app.press("Add the first NeuroBit")
        try app.press("Kind Note")
        try app.enter("What rest looks like", into: "Title")
        try app.see("Show Notes")
        try app.press("Show Media")
        try app.see("No Media yet.")

        print("Actions without a Goal")
        try app.press("Focus Zone")
        try app.see("A DuoCycle is eight weeks toward one to three priorities. Start one, and the days left show here.")
        try app.press("New DuoCycle")
        try app.press("Cancel")
        try app.gone("Cancel")
        try app.enter("Water the plants", into: "New Action")
        try app.see("Water the plants, P2")
        try app.press("Day after")
        try app.enter("Pack the bags", into: "New Action")
        try app.see("Pack the bags, P2")
        try app.press("Week")
        try app.see("Water the plants, planned for Thursday, 28 January")
        try app.see("Pack the bags, planned for Friday, 29 January")
        try app.see("No active Goals yet")
        try shoot(app, "week-upkeep")

        print("a first life")
        try app.press("Alignment Zone")
        try app.see("What is your life for?")
        try app.see("Your Goals go under Life Aspirations, so start with one.")
        try shoot(app, "overview-empty")
        try app.press("Write your Purpose")
        try app.type("Leave things better.", into: "Purpose", role: "AXTextArea")
        try app.press("Save")
        try app.gone("Write your Purpose")
        try app.type("Health", into: "New Life Aspiration")
        try app.enter("To be there for a long time", into: "Why it matters")
        try app.see("What to fix in Health")
        try shoot(app, "overview-to-fix")
        try app.press("Health, No active Goal, 1 to fix")
        try app.press("Add a Goal")
        try app.see("Still needs a title and a target date.")
        try app.type("Walk every day", into: "Title")
        try app.see("Still needs a target date.")
        try app.type("30 June", into: "Target")
        try app.see("Wednesday, 30 June")
        try shoot(app, "goal-form")
        try app.press("Create")
        try app.see("Goal, Not started, target 30 Jun")
        try app.press("Week")
        try app.see("Activate Walk every day")
        try app.press("Day")
        try app.see("Not started: Walk every day")
        try shoot(app, "day-goal-waiting")
        try app.press("Activate Walk every day")
        try app.gone("Not started: Walk every day")
        try app.press("Alignment Zone")
        try app.press("Goal Walk every day, Active")
        try app.press("Add project, Walk every day")
        try app.type("Find good shoes", into: "Title")
        try app.enter("2027-02-28", into: "Target")
        try app.press("Project Find good shoes")
        try app.press("Activate, Find good shoes")
        try app.press("Add an Action to Find good shoes")
        try app.enter("Visit the shoe shop", into: "New Action")
        try app.see("Visit the shoe shop, P2, serves Walk every day")
        try app.see("1 of 2 serve a Goal")

        try app.press("DuoCycle")
        try app.press("New DuoCycle")
        try app.type("2027-01-25", into: "Starts")
        try app.enter("Walk 100 km", into: "Priority 1")
        try app.see("Priorities, 0 of 1 achieved")
        try app.press("Edit priorities")
        try app.enter("Walk 120 km", into: "Priority 1")
        try await stored("the new priority in week 1") { try await life().duoCycle?.priorities[0].title == "Walk 120 km" }
        try shoot(app, "first-duocycle")
        try check(try await life().gaps.isEmpty, "nothing left out")
    }
}
