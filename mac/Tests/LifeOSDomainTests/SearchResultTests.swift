import LifeOSDomain
import Testing

private let thursday = Day(iso: "2027-01-28")!

@Test func aFoundActionSaysWhatBecameOfItAndWhen() {
    func name(_ doDate: Day, done: Day? = nil, dropped: Day? = nil, waiting: Day? = nil) -> String {
        SearchResult.FoundAction(id: RecordID(), doDate: doDate, completedOn: done, droppedOn: dropped, waitingSince: waiting)
            .name(today: thursday)
    }
    #expect(name(thursday) == "Action, today")
    #expect(name(thursday.adding(-9)) == "Action, 19 Jan")
    #expect(name(thursday, done: thursday.adding(-11)) == "Action, done 17 Jan")
    #expect(name(thursday, dropped: thursday.adding(-10)) == "Action, dropped 18 Jan")
    #expect(name(thursday, waiting: thursday.adding(-8)) == "Action, waiting since 20 Jan")
}

@Test func goalsAndOpenActionsAreFoundByTheirTitles() throws {
    let aspiration = LifeAspiration(id: RecordID(), title: "Health that lasts", isActive: true)
    func goal(_ title: String, _ target: Int, _ status: Goal.Status) -> Goal {
        Goal(id: RecordID(), aspiration: aspiration.id, title: title, target: thursday.adding(target), status: status, createdOn: thursday)
    }
    let marathon = goal("Run a marathon", 90, .active)
    let morning = Routine(
        id: RecordID(), goal: marathon.id, title: "Run at dawn", status: .active, days: .weekly(Weekdays(iso: [1, 2, 3, 4, 5, 6, 7])), createdOn: thursday)
    func action(_ title: String, _ day: Int, of routine: Routine? = nil, waiting: Day? = nil, done: Day? = nil, dropped: Day? = nil) throws -> Action {
        var details = Action.Details()
        details.waitingSince = waiting
        return Action(
            title: try Title(title), doDate: thursday.adding(day), priority: .p2, completedOn: done, droppedOn: dropped,
            link: routine.map { .routine($0.id) } ?? .none, details: details)
    }
    let life = LifeData(
        today: thursday,
        alignment: Alignment(
            aspirations: [aspiration], goals: [goal("Run a 5K", 10, .completed), marathon, goal("Learn to run", 120, .notStarted)], projects: [],
            routines: [morning]),
        actions: [
            try action("Run the numbers", 5), try action("Buy running shoes", -1), try action("Run to Priya", -5, waiting: thursday.adding(-3)),
            try action("Run at dawn", -2, of: morning), try action("Run at dawn", 0, of: morning),
            try action("Run done", 0, done: thursday), try action("Run dropped", 0, dropped: thursday), try action("Rerun the test", 0),
        ])
    func found(_ typed: String) -> [String] { life.goalsAndOpenActions(titled: typed).map(\.title) }
    #expect(found("run") == ["Run a marathon", "Learn to run", "Run to Priya", "Run at dawn", "Run the numbers", "Run a 5K", "Buy running shoes"])
    #expect(found("the numbers") == ["Run the numbers"])
    #expect(found("rtp").isEmpty, "first letters are for commands")
    #expect(found(" ").isEmpty)
}

@Test func aFoundActionIsOnTheDayWhoseListHasIt() throws {
    let aspiration = LifeAspiration(id: RecordID(), title: "Health that lasts", isActive: true)
    let goal = Goal(
        id: RecordID(), aspiration: aspiration.id, title: "Half marathon", target: thursday.adding(90), status: .active, createdOn: thursday)
    let routine = Routine(
        id: RecordID(), goal: goal.id, title: "Morning run", status: .active, days: .weekly(Weekdays(iso: [1, 2, 3, 4, 5, 6, 7])), createdOn: thursday)
    func action(_ day: Int, of routine: Routine? = nil, waiting: Day? = nil) throws -> Action {
        var details = Action.Details()
        details.waitingSince = waiting
        return Action(
            title: try Title("Run"), doDate: thursday.adding(day), priority: .p2, link: routine.map { .routine($0.id) } ?? .none,
            details: details)
    }
    let coming = try action(5), overdue = try action(-5), waits = try action(-5, waiting: thursday.adding(-3))
    let missed = try action(-5, of: routine), latest = try action(0, of: routine)
    let life = LifeData(
        today: thursday,
        alignment: Alignment(aspirations: [aspiration], goals: [goal], projects: [], routines: [routine]),
        actions: [coming, overdue, waits, missed, latest])
    func day(of action: Action, done: Day? = nil, dropped: Day? = nil) -> Day {
        life.day(listing: .init(id: action.id, doDate: action.doDate, completedOn: done, droppedOn: dropped, waitingSince: action.waitingSince))
    }

    #expect(day(of: coming) == thursday.adding(5))
    #expect(day(of: overdue) == thursday, "the Backlog is on today")
    #expect(day(of: waits) == thursday)
    #expect(day(of: missed) == missed.doDate, "the Backlog has only the latest of a Routine")
    #expect(day(of: overdue, done: thursday.adding(-2)) == thursday.adding(-2))
    #expect(day(of: overdue, dropped: thursday.adding(-1)) == thursday.adding(-1))
}
