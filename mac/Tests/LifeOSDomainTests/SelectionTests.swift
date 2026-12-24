import Testing

@testable import LifeOSDomain

private let thursday = Day(iso: "2027-01-28")!
private let rows = (0..<5).map { _ in RecordID<Action>() }

private func places(_ selection: ActionSelection?) -> [Int] { rows.indices.filter { selection?.ids.contains(rows[$0]) == true } }

@Test func shiftSelectsFromWhereTheSelectionStarted() {
    var selection = ActionSelection(rows[2])
    selection.extend(to: rows[4], in: rows)
    #expect(places(selection) == [2, 3, 4])
    #expect(selection.lead == rows[4], "the keyboard goes along")
    selection.extend(to: rows[3], in: rows)
    #expect(places(selection) == [2, 3], "back again")
    selection.extend(to: rows[1], in: rows)
    #expect(places(selection) == [1, 2], "over the start, to the other side")
}

@Test func commandAddsARowAndTakesItOut() {
    let two = ActionSelection(rows[0]).toggling(rows[3], in: rows)
    #expect(places(two) == [0, 3])
    #expect(two?.lead == rows[3])
    var more = two
    more?.extend(to: rows[4], in: rows)
    #expect(places(more) == [0, 3, 4], "⇧ starts at the last one, and leaves the others")
    let one = two?.toggling(rows[3], in: rows)
    #expect(places(one) == [0])
    #expect(one?.lead == rows[0], "the keyboard is always on a selected one")
    #expect(one?.toggling(rows[0], in: rows) == nil)
}

@Test func whatLeavesTheListLeavesTheSelection() throws {
    let all = try (0..<4).map { Action(title: try Title("a\($0)"), doDate: thursday, priority: .p2) }
    func plan(_ actions: [Action]) -> DayPlan {
        let none = Alignment(aspirations: [], goals: [], projects: [], routines: [])
        let life = LifeData(today: thursday, alignment: none, actions: actions, duoCycle: nil, trackers: [])
        return DayPlan(DaySnapshot(life: life, day: thursday, entry: DailyEntry(date: thursday)))
    }
    let before = plan(all), ids = before.actions.map(\.id)
    let three = ActionSelection(Array(ids[0...2]))
    func left(_ gone: Int...) -> ActionSelection? {
        plan(all.filter { action in !gone.contains { ids[$0] == action.id } }).remaining(three, before: before)
    }
    #expect(left() == three)
    #expect(left(1)?.ids == [ids[0], ids[2]])
    #expect(left(0, 1, 2)?.ids == [ids[3]], "the one that took the place")
}

@Test func eachChangeTakesTheOnesItIsFor() throws {
    let health = LifeAspiration(id: RecordID(), title: "Health", isActive: true)
    let goal = Goal(
        id: RecordID(), aspiration: health.id, title: "Run", target: Day(iso: "2027-06-30")!, status: .active, createdOn: thursday)
    let run = Routine(id: RecordID(), goal: goal.id, title: "Easy run", status: .active, days: .weekly(Weekdays(iso: [4, 5])))
    func action(_ title: String, on day: Day = thursday, done: Day? = nil, dropped: Day? = nil, _ link: Action.Link = .none) throws -> Action {
        Action(title: try Title(title), doDate: day, priority: .p2, completedOn: done, droppedOn: dropped, link: link)
    }
    var details = Action.Details()
    details.waitingSince = thursday.adding(-3)
    let waits = Action(title: try Title("waits"), doDate: thursday, priority: .p2, details: details)
    let (open, there) = (try action("open"), try action("there", on: thursday.adding(1)))
    let (done, dropped) = (try action("done", done: thursday), try action("dropped", dropped: thursday))
    let missed = try action("missed run", on: thursday.adding(-1), .routine(run.id))
    let planned = try action("run", .routine(run.id))
    let life = LifeData(
        today: thursday, alignment: Alignment(aspirations: [health], goals: [goal], projects: [], routines: [run]),
        actions: [waits, open, there, done, dropped, missed, planned], duoCycle: nil, trackers: [])
    let expected = try #require(life.actions.first { $0.isExpected && $0.doDate == thursday.adding(1) })
    let all = [waits, open, there, done, dropped, missed, planned, expected].map(\.id)
    func split(_ change: SharedChange) -> [[String]] {
        let (go, stay) = life.split(all, by: change)
        return [go.map(\.title.text), stay.map(\.title.text)]
    }
    #expect(split(.complete(on: thursday)) == [["waits", "open", "there", "missed run", "run"], []])
    #expect(split(.drop(on: thursday)) == [["waits", "open", "there", "missed run", "run"], []])
    #expect(split(.move(to: thursday)) == [["there"], ["missed run"]], "the Routine has its Action that day")
    // The Routine has only what it will bring there, which gives way. One of two then goes.
    #expect(split(.move(to: thursday.adding(1))) == [["waits", "open", "missed run"], ["run"]])
}

/// On a past day, one that was done later was still open.
@Test func aPastDayCompletesWhatWasDoneLater() throws {
    let late = Action(title: try Title("late"), doDate: thursday.adding(-2), priority: .p2, completedOn: thursday)
    let none = Alignment(aspirations: [], goals: [], projects: [], routines: [])
    let life = LifeData(today: thursday, alignment: none, actions: [late], duoCycle: nil, trackers: [])
    #expect(life.split([late.id], by: .complete(on: thursday.adding(-2))).go == [late])
    #expect(life.split([late.id], by: .complete(on: thursday)).go == [])
}
