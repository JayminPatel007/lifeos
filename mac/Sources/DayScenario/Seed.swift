import Foundation
import LifeOSDomain
import LifeOSServer

/// Fills an empty server with the sample day the design was drawn with.
func seed(_ api: SeedAPI, _ repository: GRPCRepository, today: Day) async throws {
    let health = try await api.aspiration("Health that lasts")
    let work = try await api.aspiration("Work I would show my kids")
    _ = try await api.aspiration("A home people visit")
    let money = try await api.aspiration("Money without worry")

    func goal(_ title: String, in aspiration: String, _ target: String, project: String) async throws
        -> RecordID<Project>
    {
        let goal = try await api.activeGoal(title, aspiration: aspiration, target: target)
        if title.hasPrefix("Run") { runGoal = goal }
        return try await api.activeProject(project, goal: goal, target: target)
    }
    var runGoal = ""
    let run = try await goal("Run a 10K under 60 minutes", in: health, "2027-06-30", project: "Fix the left knee")
    let sleep = try await goal("Sleep 7.5 hours on average", in: health, "2027-03-31", project: "Darken the bedroom")
    let beta = try await goal("Open Fieldnote to customers", in: work, "2027-05-28", project: "Open the beta")
    let save = try await goal("Six months of savings", in: money, "2027-11-30", project: "Move savings")

    @discardableResult
    func add(_ title: String, _ priority: Priority, _ day: Day, _ project: RecordID<Project>? = nil, done: Bool = false)
        async throws -> RecordID<Action>
    {
        let action = Action(
            title: try Title(title), doDate: day, priority: priority, link: project.map { .project($0) } ?? .none)
        try await repository.create(action)
        if done { try await repository.complete(action.id, on: day) }
        return action.id
    }

    // Monday to Wednesday: what each day finished, by Goal.
    let finished: [[(RecordID<Project>?, Int)]] = [
        [(run, 1), (beta, 2), (nil, 2)], [(beta, 2), (save, 1), (nil, 1)], [(run, 1), (beta, 3), (sleep, 1), (nil, 1)],
    ]
    for (offset, groups) in finished.enumerated() {
        for (group, (project, count)) in groups.enumerated() {
            for n in 1...count { try await add("Done \(offset).\(group).\(n)", .p3, today.monday.adding(offset), project, done: true) }
        }
    }
    try await add("Renew car insurance", .urgent, today.adding(-2))
    try await add("Reply to Anika about the contract", .p1, today.adding(-1), beta)
    try await add("Dentist at 16:30", .scheduled, today)
    let draft = try await add("Finish the pricing page draft", .p1, today, beta)
    try await add("Fix the sign-up email", .p1, today, beta)
    let mum = try await add("Call Mum about the March visit", .p2, today)
    try await add("Book physio for the left knee", .p2, today, run)
    try await add("Compare two index funds", .p3, today, save)
    try await add("Order running socks", .quick, today)
    try await add("Check passport expiry", .reminder, today)
    try await add("Send the January invoice", .p1, today, done: true)
    try await add("Water the plants", .quick, today, done: true)
    let morning = try await api.routineToday("Morning run", goal: runGoal, today: today)
    try await repository.complete(morning, on: today)
    try await add("Send the beta invites", .p2, today.adding(1), beta)
    try await add("Clean the kitchen shelves", .p3, today.adding(2))
    try await add("Long run, 9 km", .p2, today.adding(3), run)

    try await repository.save(DailyEntry(date: today, success: [draft, mum, morning]))
    try await api.duoCycle(start: "2027-01-04", priority: "Run 8 km without walking")
    for (name, kind, value) in [
        ("Sleep", Tracker.Kind.number(unit: "h", decimals: 1), TrackedValue.number("7.4")), ("Energy", .scale, .scale(4)),
        ("Ran", .yesNo, .yesNo(true)), ("Deep work", .number(unit: "h", decimals: 1), nil),
    ] as [(String, Tracker.Kind, TrackedValue?)] {
        let tracker = try await api.tracker(name, kind)
        if let value { try await repository.record(value, for: tracker, on: today, today: today) }
    }
}
