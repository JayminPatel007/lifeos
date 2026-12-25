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
