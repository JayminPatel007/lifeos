import LifeOSDomain
import LifeOSServer

/// Fills an empty server with the life that the design was drawn with.
/// Its Routines were created on `routinesSince`, or today.
package func seed(_ server: GRPCRepository, today: Day, routinesSince: Day? = nil) async throws {
    let monday = today.monday, year = Day(year: today.year, month: 1, day: 1)!
    func date(_ text: String) -> Day { Day(iso: "2027-\(text)")! }

    // Topics
    var topics: [String: RecordID<Topic>] = [:]
    for (title, details) in [
        ("Product", "Building Fieldnote and finding who needs it"), ("Writing", "Clear pages, emails and docs"),
        ("Running", "Training, injuries and races"), ("Money", "Saving, investing and tax"),
        ("Sleep", "What helps and what does not"), ("Family", "Mum, birthdays and visits"),
        ("Cooking", "Meals worth making again"), ("Photography", "Light, film and places"),
    ] {
        let topic = Topic(title: title, details: details)
        try await server.create(topic)
        topics[title] = topic.id
    }
    func ids(_ names: [String]) -> [RecordID<Topic>] { names.map { topics[$0]! } }

    // Alignment
    try await server.save(
        PillarsAndPurpose(
            purpose: "Build useful things, stay well enough to enjoy them, and keep a table people want to come back to.",
            pillars: ["Health", "Honesty", "Craft", "Family"]))
    func aspiration(_ title: String, _ why: String) async throws -> RecordID<LifeAspiration> {
        let new = LifeAspiration(id: RecordID(), title: title, why: why, isActive: true)
        try await server.create(new)
        return new.id
    }
    let health = try await aspiration("Health that lasts", "Strong, rested and moving well at eighty.")
    let work = try await aspiration("Work I would show my kids", "Useful, honest and built with care.")
    _ = try await aspiration("A home people visit", "A table that is easy to join.")
    let money = try await aspiration("Money without worry", "Enough set aside that a bad month stays small.")

    func goal(
        _ title: String, _ aspiration: RecordID<LifeAspiration>, _ target: String, _ status: Goal.Status = .active,
        _ names: [String] = []
    ) async throws -> RecordID<Goal> {
        let new = Goal(
            id: RecordID(), aspiration: aspiration, title: title, target: date(target), status: .notStarted,
            topics: ids(names), createdOn: Day(iso: "2026-12-14")!)
        try await server.create(new)
        if status != .notStarted { try await server.set(Goal.Status.active, of: new.id) }
        if status == .completed { try await server.set(Goal.Status.completed, of: new.id) }
        return new.id
    }
    let run = try await goal("Run a 10K under 60 minutes", health, "06-30", .active, ["Running"])
    let sleep = try await goal("Sleep 7.5 hours on average", health, "03-31", .active, ["Sleep"])
    _ = try await goal("Swim 1 km without stopping", health, "09-30", .notStarted)
    let check = try await goal("Full health check", health, "01-15", .completed)
    let beta = try await goal("Open Fieldnote to customers", work, "05-28", .active, ["Product", "Writing"])
    let save = try await goal("Six months of savings", money, "11-30", .active, ["Money"])

    func project(_ title: String, _ goal: RecordID<Goal>, _ target: String, _ status: Project.Status = .active)
        async throws -> RecordID<Project>
    {
        let new = Project(id: RecordID(), goal: goal, title: title, target: date(target), status: .planned)
        try await server.create(new)
        if status == .onHold { try await server.set(Project.Status.onHold, of: new.id) }
        if status == .active || status == .completed { try await server.set(Project.Status.active, of: new.id) }
        if status == .completed { try await server.set(Project.Status.completed, of: new.id) }
        return new.id
    }
    let plan = try await project("10K training plan", run, "05-30")
    _ = try await project("Pick a race and register", run, "03-15")
    let knee = try await project("Fix the left knee", run, "02-28")
    _ = try await project("Buy race shoes", run, "01-16", .completed)
    let bedroom = try await project("Darken the bedroom", sleep, "02-14", .onHold)
    let open = try await project("Open the beta", beta, "02-19")
    _ = try await project("Set up billing", beta, "04-30", .planned)
    let move = try await project("Move savings", save, "02-28")

    func routine(_ title: String, _ goal: RecordID<Goal>, isActive: Bool = true) async throws -> RecordID<Routine> {
        let new = Routine(id: RecordID(), goal: goal, title: title, status: .active, createdOn: routinesSince ?? today)
        try await server.create(new)
        if !isActive { try await server.set(Routine.Status.paused, of: new.id) }
        return new.id
    }
    let morningRun = try await routine("Morning run", run)
    _ = try await routine("Strength session", run)
    _ = try await routine("Screens off at 22:00", sleep, isActive: false)
    _ = try await routine("Talk to one customer", beta)
    _ = try await routine("Friday money check", save)

    // Actions
    @discardableResult
    func add(
        _ title: String, _ priority: Priority, _ day: Day, _ project: RecordID<Project>? = nil, done: Bool = false,
        _ names: [String] = []
    ) async throws -> RecordID<Action> {
        let action = Action(
            title: try Title(title), doDate: day, priority: priority, link: project.map { .project($0) } ?? .none)
        try await server.create(action)
        if done { try await server.complete(action.id, on: day) }
        if !names.isEmpty { try await server.setTopics(ids(names), of: action.id) }
        return action.id
    }

    // What the three weeks before this one finished
    let past: [(RecordID<Project>, [[String]])] = [
        (plan, [
            ["Easy run, 4 km", "Tempo run, 3 km", "Long run, 6 km"], ["Easy run, 5 km", "Long run, 7 km"],
            ["Easy run, 5 km", "Hill repeats", "Recovery run, 3 km", "Long run, 8 km"],
        ]),
        (open, [
            ["List who could test the beta", "Write to Priya about the beta", "Fix the crash on old iPhones", "Set up the test accounts"],
            [
                "Draft the sign-up page", "Record a two minute demo", "Fix the photo upload", "Ask Anika for a contract",
                "Answer the first tester", "Tidy the settings screen",
            ],
            [
                "Send Priya the first build", "Fix the map on slow networks", "Write the welcome email", "Test sign-up on a new phone",
                "List what testers ask for",
            ],
        ]),
        (bedroom, [["Measure the window", "Order blackout fabric"], ["Return the wrong curtain rail"], []]),
        (move, [[], ["List every account and its interest"], []]),
    ]
    for (project, weeks) in past {
        for (week, titles) in weeks.enumerated() {
            for (offset, title) in titles.enumerated() {
                try await add(title, .p3, monday.adding((week - 3) * 7 + offset), project, done: true)
            }
        }
    }
    // Monday to Wednesday. A star marks a success Action.
    let week: [(String, [(String, RecordID<Project>?, Bool)])] = [
        ("Good start. The invite email took twice as long as I planned.",
         [("Interval session", plan, true), ("Draft the beta invite email", open, true), ("Plan the week", nil, true),
          ("Fix the date picker", open, false), ("Pay the council tax", nil, false)]),
        ("Skipped the run and felt it by 3 pm. Insurance is still open.",
         [("Ship the import fix", open, true), ("Pay the electrician", nil, true), ("Write the help page", open, false),
          ("Open a savings account", move, false)]),
        ("Priya got through sign-up without help. Best call so far.",
         [("Hill session", plan, true), ("Usability call with Priya", open, true), ("Fix the sign-up copy", open, false),
          ("Answer two testers", open, false), ("Move the phone charger", bedroom, false), ("Do the laundry", nil, false)]),
    ]
    let insurance = try await add("Renew car insurance", .urgent, today.adding(-2), nil, ["Money"])
    let anika = try await add("Reply to Anika about the contract", .p1, today.adding(-1), open)
    var call: RecordID<Action>?
    for (offset, (reflection, actions)) in week.enumerated() {
        let day = monday.adding(offset)
        var starred: [RecordID<Action>] = []
        for (title, project, isStarred) in actions {
            let id = try await add(title, .p2, day, project, done: true, title.hasSuffix("session") ? ["Running"] : [])
            if isStarred { starred.append(id) }
            if title.hasPrefix("Usability") { call = id }
        }
        if offset == 1 { starred.append(insurance) }
        if offset == 2 { starred.append(anika) }
        try await server.save(DailyEntry(date: day, success: starred, reflection: reflection))
    }

    try await add("Dentist at 16:30", .scheduled, today)
    let draft = try await add("Finish the pricing page draft", .p1, today, open, ["Writing"])
    try await add("Fix the sign-up email", .p1, today, open)
    let mum = try await add("Call Mum about the March visit", .p2, today, nil, ["Family"])
    try await add("Book physio for the left knee", .p2, today, knee, ["Running"])
    try await add("Compare two index funds", .p3, today, move, ["Money"])
    try await add("Order running socks", .quick, today, nil, ["Running"])
    try await add("Check passport expiry", .reminder, today)
    try await add("Send the January invoice", .p1, today, done: true, ["Money"])
    try await add("Water the plants", .quick, today, done: true)
    try await server.addToday(morningRun, today: today)
    let morning = try await server.life(today: today, week: monday).actions.first { $0.title.text == "Morning run" }!
    try await server.complete(morning.id, on: today)
    try await server.setTopics(ids(["Running"]), of: morning.id)
    try await server.save(DailyEntry(date: today, success: [draft, mum, morning.id]))
    try await add("Send the beta invites", .p2, today.adding(1), open)
    try await add("Clean the kitchen shelves", .p3, today.adding(2))
    try await add("Long run, 9 km", .p2, today.adding(3), plan)
    try await add("Tempo run, 5 km", .p2, today.adding(5), plan)
    try await add("Book a sports massage", .p3, today.adding(8), plan)

    // DuoCycle and reviews
    let cycle = DuoCycle(
        start: date("01-04"),
        priorities: [
            .init(title: "Run 8 km without walking", goal: run), .init(title: "Twenty people using the beta", goal: beta),
            .init(title: "Savings moved into one account", isAchieved: true),
        ])
    try await server.create(cycle)
    for start in cycle.weekStarts.prefix(3) {
        try await server.save(WeeklyReview(week: start, done: Set(ReviewStep.allCases), isComplete: true))
    }
    try await server.save(WeeklyReview(week: monday, done: [.pillars, .aspirationsWithoutGoal]))
    try await server.save(
        AnnualReview(year: 2027, highlights: "Full health check done after six years. Fieldnote has its first real tester."))

    // Trackers, from 4 January to today. `nil` is a day that was forgotten.
    let recorded: [(String, Tracker.Kind, [TrackedValue?])] = [
        ("Sleep", .number(unit: "h", decimals: 1), [
            "6.1", "6.6", nil, "7.0", "6.4", nil, "7.6", "6.8", "6.5", "7.2", nil, "6.9", nil, "7.8", "6.7", "7.3", nil, "6.8",
            "7.1", nil, "7.4", "6.8", "6.2", "7.6", "7.4",
        ].map { $0.map { .number($0) } }),
        ("Energy", .scale, [
            2, 3, nil, 3, 3, nil, 4, 3, 3, 4, nil, 3, nil, 5, 3, 3, nil, 3, 3, nil, 4, 3, 2, 4, 4,
        ].map { $0.map { .scale($0) } }),
        ("Ran", .yesNo, [
            true, true, true, nil, false, nil, nil, true, true, false, nil, false, nil, false, true, true, true, true, false, nil, false,
            true, false, true, true,
        ].map { $0.map { .yesNo($0) } }),
        ("Deep work", .number(unit: "h", decimals: 1), [
            "2.0", "3.0", "1.5", "3.5", nil, nil, nil, "3.0", "2.5", "4.0", "2.0", "1.0", nil, nil, "3.5", "3.0", "2.0", "4.5", nil, nil,
            nil, "3.5", "2.0", "4.0", nil,
        ].map { $0.map { .number($0) } }),
    ]
    for (name, kind, values) in recorded {
        let tracker = Tracker(name: name, kind: kind)
        try await server.define(tracker)
        if name == "Sleep" {
            let goal = try await server.life(today: today, week: monday).alignment.goal(sleep)!
            try await server.save(
                Goal(
                    id: goal.id, aspiration: goal.aspiration, title: goal.title, target: goal.target, status: goal.status,
                    topics: goal.topics, createdOn: goal.createdOn, tracker: tracker.id))
        }
        for (offset, value) in values.enumerated() {
            if let value { try await server.record(value, for: tracker.id, on: cycle.start.adding(offset), today: today) }
        }
    }

    // Knowledge
    @discardableResult
    func bit(
        _ title: String, _ kind: NeuroBit.Kind, _ names: [String], url: String = "", _ body: String = ""
    ) async throws -> RecordID<NeuroBit> {
        let start: NeuroBit.Kind = if case .media = kind { .media(.plan, rating: nil) } else { kind }
        let new = NeuroBit(title: title, kind: start, url: url, body: body, topics: ids(names))
        try await server.create(new)
        if kind != start {
            let stored = try await server.knowledge().neuroBits.first { $0.id == new.id }!
            try await server.save(
                NeuroBit(
                    id: new.id, title: title, kind: kind, url: url, body: body, topics: ids(names), version: stored.version))
        }
        return new.id
    }
    try await bit("Daniels’ Running Formula", .media(.viewing, rating: nil), ["Running"], "Chapter 4 next. Keep easy days at a pace where talking is easy.")
    try await bit("Why We Sleep", .media(.viewing, rating: nil), ["Sleep"])
    try await bit("Obviously Awesome", .media(.plan, rating: nil), ["Product", "Writing"], "Priya suggested it.")
    try await bit("Strength training for runners", .media(.plan, rating: nil), ["Running"], url: "https://youtube.com/watch")
    try await bit("Index funds, explained", .media(.plan, rating: nil), ["Money"], url: "https://bogleheads.org/wiki")
    let mom = try await bit("The Mom Test", .media(.completed, rating: 5), ["Product"], "Ask about their life, not about my idea.")
    try await bit("Easy runs should feel easy", .media(.completed, rating: 4), ["Running"], url: "https://youtube.com/easy")
    try await bit("Salt Fat Acid Heat", .media(.completed, rating: 4), ["Cooking"])
    try await bit("Why my knee flares up", .note, ["Running"], "It starts two days after a hill session, never after a long flat run. Shoes made no difference. Ask Omar about the outside of the hip.")
    try await bit("What good pricing pages share", .note, ["Product", "Writing"], "One price in large type, the limit stated beside it, and the first question answered before you scroll.")
    try await bit("Evenings that led to good sleep", .note, ["Sleep"], "No screen after 22:00, a cold room, and dinner before 20:00. Two of three is enough.")
    try await bit("Menus for eight people", .note, ["Cooking"], "One pot, one salad, one thing made the day before.")
    try await bit("10K plan, 12 weeks", .document, ["Running"], url: "https://drive.google.com/plan")
    try await bit("Race calendar 2027", .document, ["Running"], url: "https://worldathletics.org/calendar")
    try await bit("Savings account terms", .document, ["Money"])
    try await bit("Fieldnote brand guide", .document, ["Product"], url: "https://figma.com/fieldnote")

    func person(_ name: String, _ note: String, _ names: [String], _ spoke: [(Int, String)]) async throws -> RecordID<Person> {
        let new = Person(name: name, note: note, topics: ids(names))
        try await server.create(new)
        for (ago, note) in spoke { try await server.add(Interaction(person: new.id, on: today.adding(-ago), note: note)) }
        return new.id
    }
    _ = try await person("Priya Nair", "First beta tester, runs a field team", ["Product"], [
        (1, "Got through sign-up without help. Wants offline mode."), (13, "Sent the invite. She starts next week."),
        (41, "Showed the first screens. She liked the map."),
    ])
    _ = try await person("Mum", "Coming to stay in March", ["Family", "Cooking"], [
        (4, "Prefers the second week of March."), (11, "Dentist went fine."), (18, ""), (34, "Christmas lunch."), (60, ""),
    ])
    _ = try await person("Anika Rao", "Handles contracts", ["Product"], [
        (6, "Sent the contract with two changes."), (17, "Agreed the outline."),
    ])
    let maya = try await person("Maya Chen", "Track coach, Tuesdays", ["Running"], [
        (9, "Shorten the stride on hills."), (23, "New plan for spring."), (44, ""), (58, ""),
    ])
    _ = try await person("Omar Haddad", "Physio", ["Running"], [(56, "Knee is a hip problem. Exercises twice a week.")])
    _ = try await person("Tom Ellis", "Accountant", ["Money"], [(77, "File by the end of January.")])
    _ = try await person("Lena Fischer", "Friend, takes film photographs", ["Photography", "Cooking"], [])

    let marks: [(Notable.Item, Int, String)] = [
        (.goal(check), 15, "First one in six years. All clear."), (.person(maya), 19, "Fixed my stride in one session."),
        (.neuroBit(mom), 20, "Changed how I ask people about Fieldnote."),
        (.action(call!), 27, "She got through sign-up alone. The first proof that it works."),
    ]
    for (item, day, note) in marks {
        try await server.mark(Notable(item: item, title: "", markedOn: year.adding(day - 1), note: note))
    }
}
