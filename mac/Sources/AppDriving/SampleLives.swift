import LifeOSDomain
import LifeOSServer

/// Each fits a SAMPLE-LIFE file of the user-test skill.
package enum SampleLife: String, CaseIterable {
    case month, crowded, long

    package func fill(_ server: GRPCRepository, today: Day) async throws {
        // Old enough in the long life for a neglected Routine to look like one.
        try await seed(server, today: today, routinesSince: self == .long ? historyStart : nil)
        switch self {
        case .month: break
        case .crowded: try await crowd(server, today: today)
        case .long: try await addHistory(to: server, today: today)
        }
    }
}

private func add(
    _ title: String, _ priority: Priority, _ day: Day, _ project: RecordID<Project>?, to server: GRPCRepository
) async throws -> RecordID<Action> {
    let action = Action(title: try Title(title), doDate: day, priority: priority, link: project.map { .project($0) } ?? .none)
    try await server.create(action)
    return action.id
}

private func crowd(_ server: GRPCRepository, today: Day) async throws {
    var aspirations: [RecordID<LifeAspiration>] = []
    for (title, why) in [
        ("There for my kids", "At the table, and not on the phone."), ("A garden that feeds us", "Something fresh from May to October."),
        ("Music in the house", "Play well enough to play along."), ("Good with my hands", "Fix it before buying a new one."),
        ("Useful on our street", "Know the neighbours by name."),
    ] {
        let new = LifeAspiration(id: RecordID(), title: title, why: why, isActive: true)
        try await server.create(new)
        aspirations.append(new.id)
    }
    func project(_ title: String, by target: String, for goal: String, _ aspiration: RecordID<LifeAspiration>, by end: String)
        async throws -> RecordID<Project>
    {
        let goal = Goal(
            id: RecordID(), aspiration: aspiration, title: goal, target: Day(iso: end)!, status: .notStarted,
            createdOn: Day(iso: "2026-12-14")!)
        try await server.create(goal)
        try await server.set(Goal.Status.active, of: goal.id)
        let project = Project(id: RecordID(), goal: goal.id, title: title, target: Day(iso: target)!, status: .planned)
        try await server.create(project)
        try await server.set(Project.Status.active, of: project.id)
        return project.id
    }
    let play = try await project(
        "Costumes for the school play", by: "2027-02-12", for: "Help run the school play", aspirations[0], by: "2027-03-20")
    let party = try await project(
        "Permit for the street party", by: "2027-02-05", for: "A street party in May", aspirations[4], by: "2027-05-22")

    let work: [(String, Priority, RecordID<Project>?)] = [
        ("Answer the school about the play", .urgent, play), ("Send Anika the signed contract", .urgent, nil),
        ("Call with the investor", .scheduled, nil), ("Pick up Ana from school", .scheduled, nil),
        ("Parents’ evening", .scheduled, nil), ("Finish the slides for Monday", .p1, nil), ("Reply to nine testers", .p1, nil),
        ("Fill in the permit form", .p1, party), ("Review the new logo", .p2, nil), ("Buy fabric for six costumes", .p2, play),
        ("Ask the neighbours for a date", .p2, party), ("Practise piano for 20 minutes", .p2, nil),
        ("Read the insurance offer", .p2, nil), ("Order seeds before they sell out", .p3, nil), ("Fix the kitchen tap", .p3, nil),
        ("Bake for the school sale", .p3, play), ("Write a reference for Tom", .p3, nil), ("Sort the garden shed", .p4, nil),
        ("Return the library books", .quick, nil), ("Pay for the school trip", .quick, nil), ("Print the permit map", .quick, party),
        ("Renew the parking card", .reminder, nil),
    ]
    for (title, priority, project) in work {
        let id = try await add(title, priority, today, project, to: server)
        let times = ["Call with the investor": "15:30", "Pick up Ana from school": "15:30", "Parents’ evening": "18:00"]
        if let time = times[title] { try await server.setTime(TimeOfDay(written: time), of: id) }
    }
    for (days, title) in [
        (1, "Call the plumber"), (1, "Answer Lena about the exhibition"), (2, "Tune the piano"), (3, "Thank the last testers"),
        (4, "Clear out the inbox"), (6, "Compare broadband prices"), (8, "Book the summer holiday"), (9, "Fix Ana’s bike"),
        (13, "Write to the garden club"),
    ] { _ = try await add(title, .p2, today.adding(-days), nil, to: server) }
    for title in [
        "Prepare the investor numbers", "Cut out the costumes", "Collect signatures for the party", "Bring cake to school",
        "Test the new build", "Sow the chillies", "Visit Mum’s new doctor online", "Repair the garden gate", "Plan the week’s meals",
        "Answer the bank", "Interview a designer", "Piano lesson",
    ] { _ = try await add(title, .p2, today.adding(1), nil, to: server) }
}

private let historyStart = Day(iso: "2026-03-30")!

private func addHistory(to server: GRPCRepository, today: Day) async throws {
    let first = historyStart, sampleLifeStart = Day(iso: "2027-01-04")!
    let days = first.days(until: sampleLifeStart)
    let summerBreak = first.days(until: Day(iso: "2026-07-20")!) / 7..<first.days(until: Day(iso: "2026-09-14")!) / 7
    func day(_ week: Int, _ weekday: Int = 0) -> Day { first.adding(week * 7 + weekday) }

    let life = try await server.life(today: today, week: today.monday)
    func aspiration(_ title: String) -> RecordID<LifeAspiration> { life.alignment.aspirations.first { $0.title == title }!.id }
    func routine(_ title: String) -> RecordID<Routine> { life.alignment.routines.first { $0.title == title }!.id }
    let health = aspiration("Health that lasts"), work = aspiration("Work I would show my kids")

    // Goals, each with the Project that carried it
    func goal(
        _ title: String, _ aspiration: RecordID<LifeAspiration>, _ target: String, _ status: Goal.Status, from week: Int, _ project: String
    ) async throws -> (goal: RecordID<Goal>, project: RecordID<Project>) {
        let goal = Goal(
            id: RecordID(), aspiration: aspiration, title: title, target: Day(iso: target)!, status: .notStarted, createdOn: day(week))
        try await server.create(goal)
        try await server.set(Goal.Status.active, of: goal.id)
        let part = Project(id: RecordID(), goal: goal.id, title: project, target: goal.target, status: .planned)
        try await server.create(part)
        try await server.set(Project.Status.active, of: part.id)
        try await server.set(status == .completed ? Project.Status.completed : .onHold, of: part.id)
        if status == .dropped { try await server.drop(goal.id, on: goal.target) } else { try await server.set(status, of: goal.id) }
        return (goal.id, part.id)
    }
    let leave = try await goal("Work for myself", work, "2026-06-30", .completed, from: 0, "Leave the agency")
    let five = try await goal("Run 5 km without stopping", health, "2026-10-31", .completed, from: 2, "Couch to 5K")
    let letter = try await goal("Publish a newsletter every week", work, "2026-12-31", .dropped, from: 6, "The newsletter")
    let wanted = try await goal("Know whether Fieldnote is wanted", work, "2026-12-15", .completed, from: 24, "Talk to ten field teams")

    // Actions, spread over the weeks they took
    enum End { case done, dropped }
    var finished: [Day: [RecordID<Action>]] = [:]
    func spread(_ titles: [String], _ project: RecordID<Project>?, _ weeks: Range<Int>, _ ending: End = .done) async throws {
        let open = weeks.filter { !summerBreak.contains($0) }.flatMap { week in (0..<5).map { day(week, $0) } }
        for (index, title) in titles.enumerated() {
            let on = open[index * open.count / titles.count]
            let id = try await add(title, .p2, on, project, to: server)
            switch ending {
            case .done:
                try await server.complete(id, on: on)
                finished[on, default: []].append(id)
            case .dropped: try await server.drop(id, on: on.adding(3))
            }
        }
    }
    try await spread([
        "Count how many months of money I have", "Talk to Tom about going freelance", "Tell Mum about the plan", "List three first clients",
        "Read my notice period", "Write the resignation letter", "Tell my manager", "Hand over the parks project", "Register the business",
        "Open a business account", "Say goodbye to the team", "Clear the desk",
    ], leave.project, 0..<13)
    try await spread(["First day on my own"], leave.project, 13..<14)
    try await spread([
        "Buy a stopwatch", "Run one minute, walk two", "Ask Maya for a beginner plan", "Run three minutes, walk two", "First run in the rain",
        "Run 1 km without stopping", "Run 2 km without stopping",
    ], five.project, 2..<16)
    try await spread([
        "Start again after the summer", "Run 2 km again", "Run 3 km without stopping", "See Omar about the knee", "Run 4 km without stopping",
    ], five.project, 24..<29)
    let fiveKilometres = try await add("Run 5 km without stopping", .p1, day(29, 4), five.project, to: server)
    try await server.complete(fiveKilometres, on: day(29, 4))
    finished[day(29, 4), default: []].append(fiveKilometres)
    try await spread([
        "Choose a name for the newsletter", "Write issue 1", "Write issue 2", "Write issue 3", "Write issue 4", "Ask five readers what they want",
        "Write issue 5",
    ], letter.project, 6..<15)
    try await spread(["Write issue 6", "Write issue 7", "Find a guest writer", "Write issue 8"], letter.project, 24..<32, .dropped)
    try await spread([
        "List twenty field teams", "Write to the first five", "Visit the council’s tree team", "Call the river survey", "Read The Mom Test",
        "Visit a roofing company", "Write up what the first five said", "Sketch the first screen", "Show the sketch to Priya",
        "Visit the bridge inspectors", "Call three more teams", "Decide what Fieldnote will not do", "Write down who would pay",
        "Build a version to click through", "Show it to three teams",
    ], wanted.project, 25..<38)
    try await spread([
        "Do the tax return", "Repair the washing machine", "Mum’s birthday", "Change the tyres", "Book the summer trip", "Clear out the cellar",
        "Renew the passport photo", "Paint the hallway", "Dinner for eight", "Buy Christmas presents", "Post the Christmas cards",
    ], nil, 0..<40)

    // Routines
    let run = routine("Morning run"), strength = routine("Strength session"), money = routine("Friday money check")
    var runs: Set<Day> = []
    for week in 0..<40 where !summerBreak.contains(week) {
        let weekdays = week < 8 ? [1] : week < 16 ? [1, 5] : week < 36 ? [1, 3, 5] : [37, 38].contains(week) ? [] : [1]
        for weekday in weekdays {
            runs.insert(day(week, weekday))
            try await server.addToday(run, today: day(week, weekday))
        }
        if (24..<31).contains(week) { try await server.addToday(strength, today: day(week, 2)) }
        if [24, 25, 28].contains(week) { try await server.addToday(money, today: day(week, 4)) }
    }
    let added = try await server.life(today: today, week: today.monday).actions
    for action in added where action.isOpen && action.doDate < sampleLifeStart {
        guard case .routine = action.link else { continue }
        try await server.complete(action.id, on: action.doDate)
        finished[action.doDate, default: []].append(action.id)
    }

    // Days
    var reflections: [Day: String] = [:]
    for (week, weekday, text) in [
        (0, 0, "Starting this because I cannot say what last year was for."), (1, 3, "Told Tom out loud. It sounds less mad than it felt."),
        (4, 1, "Tired. Up until one again."), (6, 2, "Gave notice. Slept nine hours."), (8, 2, "Issue 2 took the whole evening. Nobody replied."),
        (10, 5, "Ran in the rain again and laughed."), (12, 4, "Last day at the agency."), (13, 1, "My own desk. Did nothing until eleven."),
        (15, 4, "Too much at once. The list is longer than the day."), (24, 0, "Back after the summer. The list is from another life."),
        (26, 3, "The tree team showed me their paper forms. This is it."), (27, 5, "Ran 3 km. In bed by half past ten all week."),
        (29, 4, "5 km without stopping. Called Mum from the park."), (31, 2, "Let the newsletter go. Relieved, which says enough."),
        (33, 1, "Three teams said they would pay. One asked when."), (35, 3, "Skipped strength again. It is always the one that goes."),
        (37, 2, "Worked until midnight twice. Snapped at the kids."), (38, 4, "No run in two weeks. The knee is an excuse."),
        (39, 3, "Good year for work. I have not had friends over once."),
    ] { reflections[day(week, weekday)] = text }
    for on in Set(finished.keys).union(reflections.keys) where on < sampleLifeStart {
        try await server.save(
            DailyEntry(
                date: on, success: Array((finished[on] ?? []).prefix(DailyEntry.maxSuccess)), reflection: reflections[on] ?? ""))
    }

    // Trackers
    let sleepTenthsByWeek = Array(repeating: 61, count: 10) + Array(repeating: 64, count: 14) + Array(repeating: 69, count: 12)
        + Array(repeating: 62, count: 4)
    let nights = [-3, 2, 0, 4, -5, 6, 1]
    func text(_ tenths: Int) -> String { "\(tenths / 10).\(tenths % 10)" }
    let trackers = Dictionary(uniqueKeysWithValues: life.trackers.map { ($0.name, $0.id) })
    for offset in 0..<days where !summerBreak.contains(offset / 7) && offset % 9 != 4 {
        let on = first.adding(offset), slept = sleepTenthsByWeek[offset / 7] + nights[offset % 7]
        let values: [(String, TrackedValue)] = [
            ("Sleep", .number(text(slept))), ("Energy", .scale(slept < 62 ? 2 : slept < 68 ? 3 : 4)), ("Ran", .yesNo(runs.contains(on))),
        ] + (offset % 7 < 5 ? [("Deep work", .number(text(offset / 7 < 13 ? 10 + nights[offset % 7] : 28 + 2 * nights[offset % 7])))] : [])
        for (name, value) in values { try await server.record(value, for: trackers[name]!, on: on, today: today) }
    }

    // DuoCycles and reviews. None was planned for the summer.
    for (week, priorities) in [
        (0, [
            DuoCycle.Priority(title: "Give notice", goal: leave.goal, isAchieved: true), .init(title: "Run for ten minutes", goal: five.goal, isAchieved: true),
        ]),
        (8, [
            .init(title: "Three paying clients", goal: leave.goal, isAchieved: true), .init(title: "Eight issues of the newsletter", goal: letter.goal),
            .init(title: "Friends over once a month"),
        ]),
        (24, [
            .init(title: "Run 5 km", goal: five.goal, isAchieved: true), .init(title: "Talk to five field teams", goal: wanted.goal, isAchieved: true),
            .init(title: "In bed by half past ten"),
        ]),
        (32, [
            .init(title: "Know who would pay for Fieldnote", goal: wanted.goal, isAchieved: true), .init(title: "Strength twice a week"),
            .init(title: "Friends over before Christmas"),
        ]),
    ] { try await server.create(DuoCycle(start: day(week), priorities: priorities)) }
    let notes = [
        3: "I plan for the person I want to be, and not for the one with two kids.", 9: "The newsletter eats the evenings that the runs need.",
        15: "Stopping for the summer. I will not pretend otherwise.", 26: "Sleep is better when I run. Nothing else I tried did that.",
        31: "Dropping a Goal gave me more than finishing one.", 37: "Work took everything again. Nobody made me.",
    ]
    for week in 0..<40 where !summerBreak.contains(week) && ![7, 14, 34, 38].contains(week) {
        try await server.save(
            WeeklyReview(week: day(week), done: Set(ReviewStep.allCases), notes: notes[week] ?? "", isComplete: true))
    }
    try await server.save(
        AnnualReview(
            year: 2026, highlights: "Left the agency. Ran 5 km. Ten field teams let me watch them work.",
            lessons: "I sleep when I run, and I run when work has an end. Every plan to see friends was the first thing to go.",
            nextFocus: "Fewer things, finished. Fieldnote with customers, without losing the evenings.", isComplete: true))

    // People and what mattered
    let people = Dictionary(uniqueKeysWithValues: try await server.knowledge().people.map { ($0.name, $0.id) })
    for (name, week, note) in [
        ("Mum", 1, "Worried about the money."), ("Mum", 12, "Proud, and still worried."), ("Mum", 29, "Told her about the 5 km."),
        ("Maya Chen", 5, "Run slower than feels right."), ("Maya Chen", 28, "Ready for five."), ("Omar Haddad", 27, "Strength, or the knee comes back."),
        ("Priya Nair", 31, "Her team fills in the same form three times."), ("Lena Fischer", 9, "Wants to come for dinner. Find a date."),
    ] { try await server.add(Interaction(person: people[name]!, on: day(week, 5), note: note)) }
    for (item, on, note) in [
        (Notable.Item.goal(leave.goal), day(12, 4), "I did the thing I had talked about for six years."),
        (.goal(five.goal), day(29, 4), "At school I was the one who walked."), (.goal(letter.goal), day(31, 2), "The first thing I ever let go on purpose."),
    ] { try await server.mark(Notable(item: item, title: "", markedOn: on, note: note)) }
}
