import Testing

@testable import LifeOSDomain

private let thursday = Day(iso: "2027-01-28")!

private func action(
    _ title: String, _ priority: Priority = .p2, on day: Day = thursday, done: Day? = nil,
    _ link: Action.Link = .none
) -> Action {
    Action(title: try! Title(title), doDate: day, priority: priority, completedOn: done, link: link)
}

@Test func daysKnowTheCalendar() {
    #expect(thursday.weekday == 3)
    #expect(thursday.monday.iso == "2027-01-25")
    #expect(thursday.long(today: thursday) == "Thursday, 28 January")
    #expect(Day(iso: "2028-02-28")!.adding(2).iso == "2028-03-01")
    #expect(Day(iso: "2027-02-29") == nil)
    #expect(Day(iso: "2027-1-2") == nil)
    #expect(Day(iso: "2026-12-31")!.long(today: thursday) == "Thursday, 31 December 2026")
    #expect(thursday.days(until: Day(iso: "2027-06-30")!) == 153)
}

@Test func theLastDayOfADuoCycleHasNoDaysLeft() {
    let cycle = DuoCycle(start: Day(iso: "2027-01-04")!)
    #expect(cycle.daysLeft(after: thursday) == 31)
    #expect(cycle.daysLeft(after: Day(iso: "2027-02-28")!) == 0)
}

@Test func threeStarsIsTheMostAndOnlyForTheDaysOwnActions() throws {
    var entry = DailyEntry(date: thursday)
    let four = (1...4).map { action("a\($0)") }
    for a in four.prefix(3) { try entry.toggleStar(a) }
    #expect(throws: DailyEntry.Refused.threeAlready) { try entry.toggleStar(four[3]) }
    try entry.toggleStar(four[0])
    #expect(entry.success == [four[1].id, four[2].id])
    #expect(throws: DailyEntry.Refused.notOnThisDay) {
        try entry.toggleStar(action("late", on: thursday.adding(-1)))
    }
}

@Test func trackerNumbersKeepTheirDecimals() throws {
    #expect(try Tracker.number(from: " 7.4 ", decimals: 1) == .number("7.4"))
    #expect(try Tracker.number(from: "", decimals: 1) == nil)
    #expect(throws: Tracker.Invalid.tooManyDecimals(allowed: 1)) { try Tracker.number(from: "7.45", decimals: 1) }
    #expect(throws: Tracker.Invalid.notANumber) { try Tracker.number(from: "7h", decimals: 1) }
}

private struct World {
    let health = LifeAspiration(id: RecordID(), title: "Health", isActive: true)
    let home = LifeAspiration(id: RecordID(), title: "Home", isActive: true)
    let run: Goal, sleep: Goal, project: Project
    init() {
        run = Goal(id: RecordID(), aspiration: health.id, title: "Run", target: Day(iso: "2027-06-30")!, isActive: true)
        sleep = Goal(id: RecordID(), aspiration: health.id, title: "Sleep", target: Day(iso: "2027-03-31")!, isActive: true)
        project = Project(id: RecordID(), goal: run.id, title: "Plan", isActive: true)
    }
    func plan(
        day: Day = thursday, overdue: [Action] = [], loads: [Int: DaySnapshot.Load], starred: [Action] = []
    ) -> DayPlan {
        DayPlan(
            DaySnapshot(
                day: day, today: thursday,
                alignment: Alignment(
                    aspirations: [health, home], goals: [sleep, run], projects: [project], goalOfRoutine: [:]),
                overdue: overdue,
                week: (0..<7).map { loads[$0] ?? .init(done: [], planned: []) },
                entry: DailyEntry(date: day, success: starred.map(\.id)), duoCycle: nil, trackers: [], values: [:]))
    }
}

@Test func todayGroupsActionsAndHidesEmptySections() {
    let w = World()
    let star = action("star", .p4), done = action("done star", .p1, done: thursday)
    let late = action("late", .urgent, on: thursday.adding(-2))
    let plan = w.plan(
        overdue: [late],
        loads: [3: .init(done: [done], planned: [action("quick", .quick), action("urgent", .urgent), star])],
        starred: [star, done])
    #expect(plan.sections.map(\.kind) == [.success, .backlog, .today])
    #expect(plan.sections[0].actions.map(\.title.text) == ["star", "done star"])
    #expect(plan.sections[0].count == "1 of 2 done")
    #expect(plan.sections[2].actions.map(\.title.text) == ["urgent", "quick"])
}

@Test func goalCardsShowWhatServesThemAndWhatIsMissing() {
    let w = World()
    let mine = action("run", .p1, .project(w.project.id))
    let plan = w.plan(loads: [
        1: .init(done: [mine, mine], planned: []), 3: .init(done: [], planned: [mine]),
    ])
    #expect(plan.cards.map(\.goal.title) == ["Run", "Sleep"], "dry Goals come last")
    #expect(plan.cards[0].status == "1 open today")
    #expect(plan.cards[0].squares == [.empty, .done(2), .empty, .planned, .empty, .empty, .empty])
    #expect(plan.cards[1].isDry && plan.cards[1].status == "Nothing today")
    #expect(plan.withoutGoal == [w.home])

    let moved = w.plan(loads: [1: .init(done: [mine], planned: [])])
    #expect(moved.cards.first { $0.goal == w.run }?.status == "Nothing today, last moved Tue")
}

@Test func otherDaysHaveTheirOwnSections() {
    let w = World()
    let done = action("done", done: thursday.adding(-1)), open = action("open", on: thursday.adding(-1))
    let load = DaySnapshot.Load(done: [done], planned: [open])
    #expect(w.plan(day: thursday.adding(-1), loads: [2: load]).sections.map(\.kind) == [.completed, .notDone])
    #expect(
        w.plan(day: thursday.adding(1), loads: [4: .init(done: [], planned: [open])]).sections.map(\.kind)
            == [.planned])
}
