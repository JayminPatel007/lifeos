import Testing

@testable import LifeOSDomain

private let thursday = Day(iso: "2027-01-28")!

private func action(
    _ title: String, _ priority: Priority = .p2, on day: Day = thursday, done: Day? = nil,
    _ link: Action.Link = .none, passed: Set<Day> = []
) -> Action {
    Action(
        title: try! Title(title), doDate: day, priority: priority, completedOn: done, link: link, passedDays: passed)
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
        run = Goal(id: RecordID(), aspiration: health.id, title: "Run", target: Day(iso: "2027-06-30")!, status: .active, createdOn: Day(iso: "2026-12-14")!)
        sleep = Goal(
            id: RecordID(), aspiration: health.id, title: "Sleep", target: Day(iso: "2027-03-31")!, status: .active, createdOn: Day(iso: "2026-12-14")!)
        project = Project(
            id: RecordID(), goal: run.id, title: "Plan", target: Day(iso: "2027-02-20")!, status: .active)
    }
    func life(
        _ actions: [Action] = [], success: [Action] = [], goals: [Goal]? = nil, duoCycles: [DuoCycle] = [],
        topics: [Topic] = [], trackers: [Tracker] = [], lastDone: [Action] = [], recent: RecentTrackers? = nil,
        projects: [Project]? = nil, routines: [Routine] = []
    ) -> LifeData {
        LifeData(
            today: thursday,
            alignment: Alignment(
                aspirations: [health, home], goals: goals ?? [sleep, run], projects: projects ?? [project], routines: routines),
            actions: actions, success: Set(success.map(\.id)), duoCycles: duoCycles, trackers: trackers,
            topics: topics, lastDone: lastDone, recentTrackers: recent)
    }
    func plan(day: Day = thursday, _ actions: [Action], starred: [Action] = []) -> DayPlan {
        DayPlan(
            DaySnapshot(life: life(actions), day: day, entry: DailyEntry(date: day, success: starred.map(\.id))))
    }
}

@Test func todayGroupsActionsAndHidesEmptySections() {
    let w = World()
    let star = action("star", .p4), done = action("done star", .p1, done: thursday)
    let late = action("late", .urgent, on: thursday.adding(-2))
    let plan = w.plan([late, done, action("quick", .quick), action("urgent", .urgent), star], starred: [star, done])
    #expect(plan.sections.map(\.kind) == [.success(.today), .today, .backlog], "what is for today comes first")
    #expect(plan.sections[0].actions.map(\.title.text) == ["star", "done star"])
    #expect(plan.sections[0].count == "1 of 2 done")
    #expect(plan.sections[1].actions.map(\.title.text) == ["urgent", "quick"])
}

@Test func aSuccessActionWithATimeComesFirst() {
    let w = World(), insurance = action("insurance", .urgent), other = action("other", .p1)
    func at(_ time: String, _ title: String) -> Action {
        Action(title: try! Title(title), doDate: thursday, priority: .p4, time: TimeOfDay(written: time))
    }
    let email = at("09:00", "email"), call = at("08:30", "call"), early = at("07:00", "early")
    let actions = [insurance, email, call, other, early]
    let plan = w.plan(actions, starred: [insurance, email, call])
    #expect(plan.sections[0].actions.map(\.title.text) == ["call", "email", "insurance"])
    #expect(plan.sections[1].actions.map(\.title.text) == ["other", "early"], "only success Actions go by time first")
    let chips = week(w.life(actions), starred: [3: [insurance, email, call]]).rows.last!.cells[3].chips
    #expect(chips.map(\.title.text) == ["call", "email", "insurance", "other", "early"])
}

@Test func theBacklogStartsWithWhatMatteredMost() {
    let w = World(), wednesday = thursday.adding(-1)
    let urgent = action("urgent", .urgent, on: wednesday), star = action("star", .p3, on: wednesday)
    let starToo = action("star too", .p1, on: thursday.adding(-9))
    let life = w.life([urgent, star, starToo], success: [star, starToo])
    let plan = DayPlan(DaySnapshot(life: life, day: thursday, entry: DailyEntry(date: thursday)))
    #expect(plan.sections.map(\.kind) == [.backlog])
    #expect(plan.actions.map(\.title.text) == ["star too", "star", "urgent"])
}

@Test func everyRowOfTodayHasAStarOrSaysWhyNot() {
    let w = World(), friday = thursday.adding(1), tuesday = thursday.adding(-2)
    func waits(_ title: String, on day: Day) -> Action {
        var details = Action.Details()
        details.waitingSince = tuesday
        return Action(title: try! Title(title), doDate: day, priority: .p2, details: details)
    }
    let star = action("star"), plain = action("plain"), wasStar = action("was star", on: tuesday)
    let cases: [(Action, RowStar?)] = [
        (star, .free(isOn: true)), (plain, .free(isOn: false)), (action("done", done: thursday), .free(isOn: false)),
        (wasStar, .comesToday(wasSuccess: true)), (action("late", on: tuesday), .comesToday(wasSuccess: false)),
        (waits("waits late", on: tuesday), .comesToday(wasSuccess: false)),
        (waits("waits ahead", on: friday), .ofAnotherDay),
        (action("done ahead", on: friday, done: thursday), .ofAnotherDay),
        (action("done late", on: tuesday, done: thursday), .ofAnotherDay),
        (Action(title: try! Title("dropped"), doDate: thursday, priority: .p2, droppedOn: thursday), nil),
    ]
    let life = w.life(cases.map(\.0), success: [wasStar])
    let today = DaySnapshot(life: life, day: thursday, entry: DailyEntry(date: thursday, success: [star.id]))
    #expect(DayPlan(today).actions.count == cases.count, "all of them are on the list")
    for (action, expected) in cases { #expect(today.star(of: action) == expected, "\(action.title.text)") }
    let past = DaySnapshot(life: life, day: tuesday, entry: DailyEntry(date: tuesday, success: [wasStar.id]))
    #expect(past.star(of: wasStar) == .was)
    #expect(past.star(of: cases[4].0) == nil, "a past day is only read")
}

@Test func aDayCountsWhatItHasToDo() {
    let w = World(), friday = thursday.adding(1)
    let running = Goal(
        id: RecordID(), aspiration: w.health.id, title: "Run", target: Day(iso: "2027-06-30")!, status: .active, createdOn: thursday)
    let jog = Routine(id: RecordID(), goal: running.id, title: "Jog", status: .active, days: .weekly(Weekdays(iso: [4, 5])), createdOn: thursday)
    var details = Action.Details()
    details.waitingSince = thursday
    let waits = Action(title: try! Title("waits"), doDate: friday, priority: .p2, details: details)
    let waitingStar = Action(title: try! Title("waiting star"), doDate: friday, priority: .p2, details: details)
    let dropped = Action(title: try! Title("dropped"), doDate: friday, priority: .p2, droppedOn: thursday)
    let actions = [
        action("a"), action("done", done: thursday), action("late", on: thursday.adding(-1)), action("b", on: friday),
        action("done ahead", on: friday, done: thursday), waits, waitingStar, dropped,
    ]
    func life(_ actions: [Action]) -> LifeData { w.life(actions, success: [waitingStar], goals: [running], routines: [jog]) }
    #expect(life(actions).plannedCount(on: thursday) == 1, "without the Backlog")
    #expect(life(actions).plannedCount(on: friday) == 3, "b, the starred one, and what the Routine will bring")
    #expect(life(actions + [action("Jog", on: friday, .routine(jog.id))]).plannedCount(on: friday) == 3, "the Routine counts once")
    #expect(life(actions).plannedCount(on: friday.adding(1)) == 0)
}

@Test func theEndOfADayLeavesWhatIsOpenAndWaitsForNoOne() {
    let w = World(), wednesday = thursday.adding(-1)
    var details = Action.Details()
    details.waitingSince = wednesday
    let waits = Action(title: try! Title("waits"), doDate: thursday, priority: .p2, details: details)
    let life = w.life([
        action("open"), action("done", done: thursday), action("late", on: wednesday), action("older", on: thursday.adding(-2)),
        action("done late", on: wednesday, done: thursday), action("ahead", on: thursday.adding(1)), waits,
    ])
    #expect(life.stillOpen(after: thursday).map(\.title.text) == ["open", "late", "older"])
    #expect(life.stillOpen(after: wednesday).map(\.title.text) == ["late"])
}

@Test func theSelectionStaysInPlaceWhenItsActionLeavesTheList() {
    let w = World()
    let a = action("a", .p1), b = action("b", .p2), c = action("c", .p3)
    let before = w.plan([a, b, c])
    #expect(w.plan([a, c]).selection(b.id, before: before) == c.id, "the one that took its place")
    #expect(w.plan([a, b]).selection(c.id, before: before) == b.id, "the last one, after the last has left")
    #expect(w.plan([]).selection(a.id, before: before) == nil)
    #expect(w.plan([c, b, a]).selection(b.id, before: before) == b.id, "still there")
    #expect(w.plan([a]).selection(nil, before: before) == nil, "nothing was selected")
}

@Test func goalCardsShowWhatServesThemAndWhatIsMissing() {
    let w = World()
    let link = Action.Link.project(w.project.id), tuesday = thursday.adding(-2)
    let two = ["a", "b"].map { action($0, on: tuesday, done: tuesday, link) }
    let plan = w.plan(two + [action("run", .p1, link)])
    #expect(plan.cards.map(\.goal.title) == ["Run", "Sleep"], "dry Goals come last")
    #expect(plan.cards[0].status == "1 today")
    #expect(plan.cards[0].squares == [.empty, .done(2), .empty, .planned, .empty, .empty, .empty])
    #expect(plan.cards[0].weekText == "Tue 2 done, Thu planned")
    #expect(plan.cards[1].isDry && plan.cards[1].status == "Nothing today")
    #expect(plan.withoutGoal == [w.home])
}

@Test func aGoalWithNothingTodaySaysWhenSomethingWasLastDone() {
    let w = World(), link = Action.Link.project(w.project.id)
    func status(_ day: Day?, on open: Day = thursday) -> String? {
        let life = w.life(lastDone: day.map { [action("a", on: $0, done: $0, link)] } ?? [])
        return DayPlan(DaySnapshot(life: life, day: open, entry: DailyEntry(date: open)))
            .cards.first { $0.goal == w.run }?.status
    }
    #expect(status(thursday.adding(-2)) == "Nothing today, last done Tue")
    #expect(status(thursday.monday) == "Nothing today, last done Mon")
    #expect(status(thursday.monday.adding(-1)) == "Nothing done since 24 Jan")
    #expect(status(Day(iso: "2025-11-02")!) == "Nothing done since 2 Nov 2025")
    #expect(status(nil) == "Nothing today")
    #expect(status(thursday.adding(-2), on: thursday.adding(1)) == "Nothing this day")
}

@Test func daysToTargetCountFromTheOpenDay() {
    let w = World(), target = w.run.target
    func text(_ day: Day) -> String? {
        w.plan(day: day, []).cards.first { $0.goal == w.run }.map { "\(abs($0.daysToTarget)) \($0.daysText)" }
    }
    #expect(text(thursday) == "153 days to target")
    #expect(text(thursday.adding(1)) == "152 days to target")
    #expect(text(thursday.adding(-3)) == "156 days to target")
    #expect(text(target.adding(-1)) == "1 day to target")
    #expect(text(target) == "0 days to target")
    #expect(text(target.adding(1)) == "1 day late")
    #expect(text(target.adding(9)) == "9 days late")
}

@Test func whatWasLastDoneIsKnownForAGoalAndForWhatServesIt() {
    let w = World(), routine = spanish(w, [])
    let ran = action("Spanish", done: thursday.adding(-3), .routine(routine.id))
    let step = action("Step", done: thursday.adding(-90), .project(w.project.id))
    let life = LifeData(
        today: thursday,
        alignment: Alignment(
            aspirations: [w.health], goals: [w.run, w.sleep], projects: [w.project], routines: [routine]),
        actions: [], lastDone: [action("Upkeep", done: thursday), ran, step])
    #expect(life.lastDone(for: w.run) == ran, "the later of its Project’s and its Routine’s")
    #expect(life.lastDone(in: w.project) == step)
    #expect(life.lastDone(of: routine) == ran)
    #expect(life.lastDone(for: w.sleep) == nil)
}

@Test func aRoutineSaysHowOftenItWasDoneLately() {
    let w = World(), routine = spanish(w, [1]), other = spanish(w, [])
    func times(_ days: Int...) -> String? {
        let done = days.map { action("Spanish", on: thursday.adding(-40), done: thursday.adding(-$0), .routine(routine.id)) }
        let rest = [action("Open", .p2, .routine(routine.id)), action("Other", done: thursday, .routine(other.id))]
        return w.life(done + rest, routines: [routine, other]).timesDone(routine)
    }
    #expect(times(0, 1, 27) == "Done 3 times in the last 4 weeks", "by the day it was done, not by its Do Date")
    #expect(times(27, 28) == "Done once in the last 4 weeks")
    #expect(times(28) == nil && times() == nil)
}

@Test func aGoalSaysWhatItsTrackerSays() {
    let w = World()
    let hours = Tracker(name: "Sleep", kind: .number(unit: "h", decimals: 1)), energy = Tracker(name: "Energy", kind: .scale)
    let ran = Tracker(name: "Ran", kind: .yesNo), old = hours.with(isArchived: true)
    func text(
        _ tracker: Tracker, _ days: Int, _ average: String?, yes: Int? = nil, _ status: Goal.Status = .active, on day: Day = thursday
    ) -> String? {
        let goal = Goal(
            id: RecordID(), aspiration: w.health.id, title: "G", target: w.run.target, status: status, createdOn: thursday,
            tracker: tracker.id)
        let recent = RecentTrackers(
            until: day,
            summaries: [TrackerSummary(tracker: tracker.id, daysRecorded: days, average: average, yesDays: yes)])
        return w.life(goals: [goal], trackers: [tracker]).measure(of: goal, in: recent)
    }
    #expect(text(hours, 20, "7") == "Sleep 7.0 h, average of 20 days in the last 4 weeks")
    #expect(text(hours, 1, "7") == "Sleep 7.0 h, from 1 day in the last 4 weeks")
    #expect(text(energy, 20, "3.3") == "Energy 3.3 of 5, average of 20 days in the last 4 weeks")
    #expect(text(ran, 20, nil, yes: 12) == "Ran 12 of 20 days in the last 4 weeks")
    #expect(text(ran, 1, nil, yes: 1) == "Ran 1 of 1 day in the last 4 weeks")
    #expect(text(hours, 0, nil) == "Sleep, nothing recorded in the last 4 weeks")
    #expect(text(hours, 20, "7", on: thursday.adding(-2)) == "Sleep 7.0 h, average of 20 days in the 4 weeks to 26 Jan")
    #expect(text(old, 5, "7") == "Sleep, archived, 7.0 h, average of 5 days in the last 4 weeks")
    #expect(text(old, 0, nil) == "Sleep, archived, nothing recorded in the last 4 weeks")
    #expect(text(hours, 20, "7", .notStarted) != nil)
    #expect(text(hours, 20, "7", .completed) == nil && text(hours, 20, "7", .dropped) == nil)
    #expect(w.life(trackers: [hours]).measure(of: w.run, in: RecentTrackers(until: thursday, summaries: [])) == nil)
    #expect(RecentTrackers.days(until: thursday) == Day(iso: "2027-01-01")!...thursday)
}

@Test func aGoalSaysHowCloseItIsToItsNumber() {
    let w = World(), users = Tracker(name: "Beta users", kind: .number(unit: "", decimals: 0))
    let savings = Tracker(name: "Savings", kind: .number(unit: "k", decimals: 1))
    func measure(_ tracker: Tracker, _ latest: (String, Day)?, reach: String, _ status: Goal.Status = .active) -> (String?, String?) {
        let goal = Goal(
            id: RecordID(), aspiration: w.health.id, title: "G", target: w.run.target, status: status, createdOn: thursday,
            tracker: tracker.id, numberToReach: reach)
        let recent = RecentTrackers(
            until: thursday, summaries: [], latest: latest.map { [.init(tracker: tracker.id, day: $0.1, value: .number($0.0))] } ?? [])
        let life = w.life(goals: [goal], trackers: [tracker], recent: recent)
        let lane = CyclePlan(life, DuoCycle(start: Day(iso: "2027-01-04")!)).others.first
        return (life.measure(of: goal, in: recent), lane?.progress)
    }
    #expect(measure(users, ("8", thursday), reach: "20") == ("Beta users, 8 of 20", "8 of 20"))
    #expect(measure(users, ("8", Day(iso: "2026-11-02")!), reach: "20").0 == "Beta users, 8 of 20 on 2 Nov")
    #expect(measure(savings, ("6", thursday), reach: "12").0 == "Savings, 6.0 of 12.0 k")
    #expect(measure(users, nil, reach: "20").0 == "Beta users, 20 to reach")
    #expect(measure(users, ("8", thursday), reach: "20", .completed).0 == nil)
}

@Test func aTrackerIsSeenWeekByWeek() {
    let sleep = Tracker(name: "Sleep", kind: .number(unit: "h", decimals: 1)), ran = Tracker(name: "Ran", kind: .yesNo)
    let unused = Tracker(name: "Unused", kind: .scale), energy = Tracker(name: "Energy", kind: .scale), cycle = DuoCycle(start: Day(iso: "2027-01-04")!)
    let mondays = TrackerWeeks.mondays(of: cycle, today: thursday)
    #expect(mondays.map(\.iso) == ["2027-01-04", "2027-01-11", "2027-01-18", "2027-01-25"])
    let recent = TrackerWeeks.mondays(of: nil, today: thursday)
    #expect(recent.count == 8 && recent.first!.iso == "2026-12-07" && recent.last == mondays.last)
    func summary(_ tracker: Tracker, _ days: Int, _ average: String?, _ yes: Int? = nil) -> TrackerSummary {
        TrackerSummary(tracker: tracker.id, daysRecorded: days, average: average, yesDays: yes)
    }
    let weeks = TrackerWeeks(of: cycle, [
        mondays[1]: [summary(sleep, 5, "7"), summary(ran, 5, nil, 3), summary(unused, 0, nil)],
        mondays[0]: [summary(sleep, 4, "6.5"), summary(ran, 0, nil, 0), summary(energy, 3, "3")],
    ])
    let rows = weeks.rows([sleep, unused, ran, energy])
    #expect(rows.map(\.figures) == [["6.5", "7.0"], ["", "3 of 5"], ["3.0", ""]])
    #expect(rows[0].words == "Sleep, week of 4 Jan 6.5 h, week of 11 Jan 7.0 h")
}

@Test func aDuoCycleReviewIsReadOnlyWhileComplete() {
    let cycle = DuoCycle(start: Day(iso: "2026-09-07")!)
    var life = World().life(duoCycles: [cycle]), review = life.review(of: cycle.id)
    #expect(review == DuoCycleReview(cycle: cycle.id), "an empty one that was never saved")
    review.write("Too much at once")
    review.complete()
    review.write("Other")
    #expect(review.notes == "Too much at once" && review.isComplete)
    review.reopen()
    review.write("Other")
    #expect(review.notes == "Other" && !review.isComplete)

    let stored = DuoCycleReview(cycle: cycle.id, notes: "Newer", version: 2)
    life.didStore(stored)
    life.didStore(DuoCycleReview(cycle: cycle.id, notes: "Older", version: 1))
    #expect(life.review(of: cycle.id) == stored)
}

@Test func trackersGoOverEachDuoCycleUpToThePresent() {
    let w = World()
    let summer = DuoCycle(start: Day(iso: "2026-07-06")!), autumn = DuoCycle(start: Day(iso: "2026-09-07")!)
    let current = DuoCycle(start: Day(iso: "2027-01-04")!), next = DuoCycle(start: Day(iso: "2027-03-01")!)
    #expect(w.life(duoCycles: [summer, autumn, current, next]).trackerCycles == [summer, autumn, current])
    #expect(w.life(duoCycles: [summer, next]).trackerCycles == [summer, nil], "the last eight weeks after it")
    #expect(w.life().trackerCycles == [nil])
    #expect(TrackerWeeks.mondays(of: autumn, today: thursday).count == 8, "all of one that is over")
}

@Test func aCardSaysWhichProjectIsDueSoon() {
    let w = World()
    func project(_ title: String, in days: Int, _ status: Project.Status = .active) -> Project {
        Project(id: RecordID(), goal: w.run.id, title: title, target: thursday.adding(days), status: status)
    }
    func due(_ projects: Project..., on day: Day = thursday) -> ProjectDue? {
        DayPlan(DaySnapshot(life: w.life(projects: projects), day: day, entry: DailyEntry(date: day)))
            .cards.first { $0.goal == w.run }!.due
    }
    let tax = project("Tax", in: 2)
    #expect(due(tax)?.text == "Tax, 2 days left" && due(tax)?.isLate == false)
    #expect(due(tax, on: thursday.adding(1))?.text == "Tax, 1 day left")
    #expect(due(tax, on: thursday.adding(2))?.text == "Tax, due this day" && due(project("Tax", in: 0))?.text == "Tax, due today")
    #expect(due(tax, on: thursday.adding(-1)) == nil, "a past day shows what it was, not what is ahead")
    #expect(due(project("Tax", in: -1))?.text == "Tax, 1 day late" && due(project("Tax", in: -1))?.isLate == true)
    #expect(due(project("Later", in: 6), tax, project("Far", in: 8))?.text == "Tax, 2 days left, and 1 more")
    #expect(due(project("Week", in: 7)) != nil && due(project("Far", in: 8)) == nil)
    #expect(due(project("Held", in: 2, .onHold), project("Done", in: 2, .completed)) == nil)
}

@Test func aPastDayDoesNotShowWhatTrackersSayToday() {
    let w = World(), recent = RecentTrackers(until: thursday, summaries: [])
    let life = w.life(recent: recent)
    func shown(_ day: Day) -> RecentTrackers? {
        DaySnapshot(life: life, day: day, entry: DailyEntry(date: day)).recentTrackers
    }
    #expect(shown(thursday) == recent && shown(thursday.adding(3)) == recent)
    #expect(shown(thursday.adding(-1)) == nil)
}

@Test func goalsHaveOneOrderByLifeAspirationThenTarget() {
    let w = World(), topic = Topic(title: "Zen"), first = Topic(title: "Art")
    func goal(_ title: String, _ aspiration: LifeAspiration, _ target: Int, _ topic: Topic) -> Goal {
        Goal(
            id: RecordID(), aspiration: aspiration.id, title: title, target: thursday.adding(target), status: .active,
            topics: [topic.id], createdOn: thursday)
    }
    let goals = [
        goal("Home soon", w.home, 5, first), goal("Health soon", w.health, 10, topic), goal("Home later", w.home, 20, first),
        goal("Health later", w.health, 30, first),
    ]
    let order = ["Health soon", "Health later", "Home soon", "Home later"]
    let life = w.life(goals: goals, topics: [topic, first])
    #expect(life.alignment.activeGoals.map(\.title) == order)
    #expect(TopicsPlan(life, KnowledgeData(neuroBits: [], people: [], interactions: [])).cards.map(\.goal.title) == order)
}

@Test func projectsAreGroupedUnderTheirGoals() {
    let w = World()
    func project(_ title: String, _ goal: Goal, _ status: Project.Status = .active) -> Project {
        Project(id: RecordID(), goal: goal.id, title: title, target: thursday, status: status)
    }
    let plan = project("Plan", w.run), bed = project("Bed", w.sleep), shoes = project("Shoes", w.run, .completed)
    let alignment = Alignment(
        aspirations: [w.health], goals: [w.run, w.sleep], projects: [plan, bed, shoes], routines: [])
    #expect(alignment.projectGroups().map(\.goal) == [w.sleep, w.run])
    #expect(alignment.projectGroups().map(\.projects) == [[bed], [plan]])
    #expect(alignment.projectGroups(with: shoes.id).last?.projects == [plan, shoes], "the one an Action has")
}

@Test func aRoutineStandsStillWithItsGoal() {
    let w = World()
    func state(_ status: Goal.Status, _ routine: Routine.Status = .active, _ actions: (Routine) -> [Action] = { _ in [] })
        -> (LifeData.RoutineState, isActive: Bool)
    {
        let goal = Goal(
            id: RecordID(), aspiration: w.health.id, title: "G", target: w.run.target, status: status, createdOn: thursday)
        let routine = Routine(id: RecordID(), goal: goal.id, title: "R", status: routine, days: .weekly(Weekdays(iso: [5])), createdOn: thursday)
        let life = LifeData(
            today: thursday,
            alignment: Alignment(aspirations: [w.health], goals: [goal], projects: [], routines: [routine]),
            actions: actions(routine))
        #expect(life.planned(of: routine).filter(\.isExpected).isEmpty == !life.alignment.isRunning(routine, on: thursday.adding(1)))
        return (life.state(of: routine), AspirationPlan(life, w.health).goals[0].isActive(.routine(routine)))
    }
    #expect(state(.active) == (.notAdded, true))
    #expect(state(.active, .active) { [action("R", on: thursday, Action.Link.routine($0.id))] } == (.added, true))
    #expect(state(.active, .active) { [action("R", done: thursday, Action.Link.routine($0.id))] } == (.done, true))
    #expect(state(.active, .paused) == (.paused, false))
    #expect(state(.active, .dropped) == (.dropped, false) && state(.dropped, .dropped) == (.dropped, false))
    #expect(state(.notStarted) == (.waiting(.notStarted), false))
    #expect(LifeData.RoutineState.waiting(.notStarted).text == "Starts with the Goal")
    #expect(LifeData.RoutineState.waiting(.completed).text == "Stopped with the Goal")
}

@Test func aGoalCardTellsTodayFromWhatIsOverdue() {
    let w = World(), link = Action.Link.project(w.project.id), tuesday = thursday.adding(-2)
    let late = action("late", on: tuesday, link), later = action("later", on: tuesday.adding(1), link)
    let now = action("now", on: thursday, link), done = action("done", done: thursday, link)
    func status(_ actions: Action...) -> String? { w.plan(actions).cards.first { $0.goal == w.run }?.status }
    #expect(status(late, later, now, done) == "1 today, 2 overdue, 1 done")
    #expect(status(late) == "1 overdue")
    #expect(status(now, done) == "1 today, 1 done")
    #expect(status(done) == "1 done today")
}

@Test func aDeadlineSpeaksUpWhenItIsNearOrThePlanIsPastIt() {
    func call(_ deadline: Int?, doDate: Int = 0, done: Day? = nil) -> Action.DeadlineCall? {
        var details = Action.Details()
        details.deadline = deadline.map(thursday.adding)
        let action = Action(title: try! Title("x"), doDate: thursday.adding(doDate), priority: .p2, completedOn: done, details: details)
        return action.deadlineCall(on: thursday)
    }
    #expect(call(nil) == nil && call(8) == nil)
    #expect(call(7) == .due(thursday.adding(7)) && call(0) == .due(thursday))
    #expect(call(20, doDate: 21) == .due(thursday.adding(20)), "it is planned for after it")
    #expect(call(20, doDate: 20) == nil)
    #expect(call(-1) == .missed(thursday.adding(-1)))
    #expect(call(0, done: thursday) == nil)
}

@Test func whatWaitsIsNotLateAndNotCounted() {
    let w = World(), link = Action.Link.project(w.project.id), tuesday = thursday.adding(-2)
    func waiting(_ title: String, on day: Day, since: Day, done: Day? = nil) -> Action {
        var details = Action.Details()
        details.waitingSince = since
        return Action(title: try! Title(title), doDate: day, priority: .p2, completedOn: done, link: link, details: details)
    }
    let late = waiting("late", on: tuesday, since: thursday.adding(-1)), coming = waiting("coming", on: thursday.adding(4), since: tuesday)
    let star = waiting("star", on: thursday, since: thursday), answered = waiting("answered", on: tuesday, since: tuesday, done: thursday)
    #expect(!late.isOverdue(on: thursday) && !answered.isWaiting)

    let today = w.plan([late, coming, star, answered, action("mine")], starred: [star])
    #expect(today.sections.map(\.kind) == [.success(.today), .today, .waiting, .completed])
    #expect(today.sections[2].actions == [coming, late], "the longest wait first")
    #expect(today.counted.map(\.title.text) == ["star", "mine", "answered"])
    #expect(today.cards.first { $0.goal == w.run }?.status == "1 today, 1 done, 2 waiting")
    #expect(w.plan([late]).cards.first { $0.goal == w.run }?.status == "Nothing today, 1 waiting")

    #expect(w.plan(day: coming.doDate, [late, coming]).sections.map(\.actions) == [[coming]])
    #expect(w.plan(day: tuesday, [late]).sections.map(\.kind) == [.notDone], "it did not wait yet")
    #expect(w.plan(day: tuesday, [waiting("x", on: tuesday, since: tuesday)]).sections.map(\.kind) == [.waiting])

    let life = w.life([late])
    #expect(life.overdue.isEmpty && !life.isUnplanned(w.run))
    #expect(week(w.life([waiting("x", on: tuesday, since: tuesday)])).rows[1].cells[1].missed.isEmpty)
}

@Test func otherDaysHaveTheirOwnSections() {
    let w = World(), wednesday = thursday.adding(-1)
    let done = action("done", on: wednesday, done: wednesday), open = action("open", on: wednesday)
    #expect(w.plan(day: wednesday, [done, open]).sections.map(\.kind) == [.completed, .notDone])
    let star = action("star", on: wednesday, done: wednesday), later = action("done later", on: wednesday, done: thursday)
    let past = w.plan(day: wednesday, [done, open, star, later], starred: [star, later])
    #expect(past.sections.map(\.kind) == [.success(.past), .completed, .notDone])
    #expect(past.sections.map { $0.actions.count } == [2, 1, 1])
    #expect(past.sections[0].count == "1 of 2 done", "what was done later was not done that day")
    #expect(past.sections[0].actions == [later, star])
    #expect(w.plan(day: thursday.adding(1), [action("next", on: thursday.adding(1))]).sections.map(\.kind) == [.planned])
}

@Test func aComingDayStartsWithWhatWouldMakeItASuccess() throws {
    let w = World(), monday = thursday.adding(4)
    let star = action("star", .p3, on: monday), open = action("open", on: monday)
    let plan = w.plan(day: monday, [open, star], starred: [star])
    #expect(plan.sections.map(\.kind) == [.success(.coming), .planned])
    #expect(plan.sections.map(\.actions) == [[star], [open]])
    #expect(plan.sections[0].title == "A success if" && plan.sections[0].count == "1")
    let ahead = action("ahead", on: monday, done: thursday)
    #expect(w.plan(day: monday, [star, ahead], starred: [star, ahead]).sections[0].count == "1 of 2 done")

    var entry = DailyEntry(date: monday)
    try entry.toggleStar(star)
    #expect(entry.success == [star.id])
}

@Test func whatARoutineWillBringCannotBeStarredYet() {
    let w = World(), monday = thursday.adding(4)
    let expected = w.life(routines: [spanish(w, [1])]).actions.filter { $0.isExpected && $0.isOn(monday) }
    #expect(expected.count == 1)
    var entry = DailyEntry(date: monday)
    #expect(throws: DailyEntry.Refused.notOnThisDay) { try entry.toggleStar(expected[0]) }
}

@Test func aPastDayKeepsWhatWasMovedAwayAndSaysWhereItWent() {
    let w = World(), wednesday = thursday.adding(-1), link = Action.Link.project(w.project.id)
    let done = action("done", on: wednesday, done: wednesday, link)
    let moved = action("moved", on: thursday, link, passed: [wednesday])
    let movedAndDone = action("moved and done", on: thursday, done: thursday, passed: [wednesday])
    let plan = w.plan(day: wednesday, [done, moved, movedAndDone], starred: [done, moved])
    #expect(plan.sections.map(\.kind) == [.success(.past), .notDone])
    #expect(plan.sections.map(\.actions) == [[moved, done], [movedAndDone]])
    #expect(plan.sections[0].count == "1 of 2 done")
    #expect(plan.cards[0].status == "1 done")
    #expect([done, moved, movedAndDone].map { $0.sequel(after: wednesday) } == [nil, .moved(to: thursday), .done(thursday)])
    #expect(moved.sequel(after: thursday) == nil, "still open there")
    #expect(dropped("gone", due: wednesday).sequel(after: wednesday) == .dropped(thursday))
    #expect(w.plan([done, moved, movedAndDone]).sections.map(\.kind) == [.today, .completed])
}

@Test func onlyADayThatHasPassedKeepsAMovedAction() {
    let friday = thursday.adding(1), wednesday = thursday.adding(-1)
    let late = action("late", on: wednesday)
    let moved = late.moved(to: friday, today: thursday)
    #expect(moved.doDate == friday && moved.isOn(wednesday) && moved.isOn(friday) && !moved.isOn(thursday))
    #expect(moved.moved(to: wednesday, today: thursday) == late, "moving back takes the move back")
    let planned = action("planned").moved(to: friday, today: thursday)
    #expect(planned.passedDays.isEmpty && !planned.isOn(thursday))
}

@Test func anOverdueActionMayHaveBeenDoneOnItsDay() {
    let wednesday = thursday.adding(-1)
    #expect(action("open", on: wednesday).missedDay(before: thursday) == wednesday)
    #expect(action("completed late", on: wednesday, done: thursday).missedDay(before: thursday) == wednesday)
    #expect(action("done", on: wednesday, done: wednesday).missedDay(before: thursday) == nil)
    #expect(action("done early", on: wednesday, done: wednesday.adding(-1)).missedDay(before: thursday) == nil)
    #expect(action("today").missedDay(before: thursday) == nil)
    #expect(dropped("gone", due: wednesday).missedDay(before: thursday) == nil)
}

// MARK: Gaps

@Test func gapsAreWhatNothingIsPlannedFor() {
    let w = World(), link = Action.Link.project(w.project.id)
    #expect(w.life().gaps.map(\.title) == ["Plan", "Sleep", "Run", "Home"], "earliest target first")
    // An overdue Action is a next Action for the Project, and nothing planned for the Goal.
    let late = w.life([action("late", on: thursday.adding(-3), link)])
    #expect(late.gaps.map(\.title) == ["Sleep", "Run", "Home"])
    #expect(w.life([action("next", on: thursday.adding(3), link)]).gaps.map(\.title) == ["Sleep", "Home"])
    #expect(late.gaps(.aspiration(w.health.id)).map(\.reason) == ["Nothing planned", "Nothing planned"])
}

@Test func anInactiveLifeAspirationAsksForNothing() {
    let w = World(), today = thursday
    func resting(_ aspiration: LifeAspiration) -> LifeAspiration {
        LifeAspiration(id: aspiration.id, title: aspiration.title, isActive: false)
    }
    let lesson = spanish(w, [4, 5]), byHand = Routine(
        id: RecordID(), goal: w.run.id, title: "Money check", status: .active, createdOn: today.adding(-60))
    let kept = action("On the list", on: today, .project(w.project.id))
    let cycle = DuoCycle(start: Day(iso: "2027-01-04")!, priorities: [.init(title: "Sleep", goal: w.sleep.id)])
    func life(_ aspirations: [LifeAspiration]) -> LifeData {
        LifeData(
            today: today,
            alignment: Alignment(aspirations: aspirations, goals: [w.sleep, w.run], projects: [w.project], routines: [lesson, byHand]),
            actions: [kept], duoCycles: [cycle])
    }
    let before = life([w.health, w.home]), after = life([resting(w.health), resting(w.home)])
    #expect(before.gaps.map(\.title) == ["Sleep", "Money check", "Home"] && after.gaps.isEmpty)
    #expect(before.plannedCount(on: today.adding(1)) == 1 && after.plannedCount(on: today.adding(1)) == 0)
    #expect(after.plannedCount(on: today) == 1, "what is on a day stays there")
    #expect(after.state(of: lesson).text == "Stopped with the Life Aspiration")
    #expect(!AspirationPlan(after, resting(w.health)).goals.contains { $0.isActive(.routine(lesson)) })
    #expect(before.summary(ofChanging: w.health) == "“Health” is inactive, and 2 Routines stop with it")
    #expect(before.summary(ofChanging: w.home) == "“Home” is inactive")
    #expect(after.summary(ofChanging: resting(w.health)) == "“Health” is active again")
    #expect(w.health.change.verb == "Make Life Aspiration inactive")
    #expect(resting(w.health).change.verb == "Make Life Aspiration active")

    func warnings(_ life: LifeData) -> [String?] {
        let plan = CyclePlan(life, cycle)
        return (plan.priorities.compactMap(\.lane) + plan.others).map(\.warning)
    }
    #expect(warnings(before) == ["Nothing planned", nil] && warnings(after) == [nil])
    let day = DayPlan(DaySnapshot(life: after, day: today, entry: DailyEntry(date: today)))
    #expect(day.withoutGoal.isEmpty && day.cards.isEmpty && day.counted == [kept])
    for step in ReviewStep.allCases { #expect(step.finding(in: after, for: WeeklyReview(week: today.monday))?.count ?? 0 == 0) }
}

@Test func aDroppedRoutineAsksForNothingAndDoesNotCome() {
    let w = World(), planned = action("next", on: thursday.adding(3), .project(w.project.id))
    func routine(_ title: String, _ status: Routine.Status, _ days: [Int] = []) -> Routine {
        Routine(
            id: RecordID(), goal: w.run.id, title: title, status: status, days: .weekly(Weekdays(iso: days)),
            createdOn: thursday.adding(-60))
    }
    let friday = thursday.adding(1), gone = routine("Lesson", .dropped, [5]), byHand = routine("Money check", .dropped)
    let kept = routine("Stretch", .paused)
    let life = w.life([planned], projects: [w.project], routines: [gone, byHand, kept])
    #expect(life.plannedCount(on: friday) == 0)
    #expect(w.life([planned], routines: [routine("Lesson", .active, [5])]).plannedCount(on: friday) == 1)
    #expect(life.gaps(.aspiration(w.health.id)).map(\.title) == ["Sleep"], "it was not done for weeks")
    #expect(AspirationPlan(life, w.health).goals[1].children.map(\.title) == ["Plan", "Stretch", "Lesson", "Money check"])
    #expect(w.life(projects: [], routines: [gone]).nextStep(for: w.run) == .addProject, "what was let go of is not offered")
    #expect([gone, kept, routine("Run", .active)].map { $0.changes.map(\.verb) } == [["Resume"], ["Resume", "Drop"], ["Pause", "Drop"]])
}

@Test func aCountOpensOnlyWhatItCounts() {
    let w = World(), life = w.life()
    #expect(life.gaps(.all) == life.gaps)
    #expect(life.gaps(.aspiration(w.home.id)).map(\.title) == ["Home"])
    #expect(life.gaps(.standingStill).map(\.title) == ["Plan"])
    #expect(life.gaps(.aspirationsWithoutGoal).map(\.title) == ["Home"])
    #expect(ReviewStep.stalledProjects.finding(in: life, for: WeeklyReview(week: thursday.monday))?.text == "1 Project with no next Action")
    #expect(ReviewStep.aspirationsWithoutGoal.finding(in: life, for: WeeklyReview(week: thursday.monday))?.place == .gaps(.aspirationsWithoutGoal))
    #expect(ReviewStep.pillars.finding(in: life, for: WeeklyReview(week: thursday.monday)) == nil)
    let planned = w.life([action("next", on: thursday, .project(w.project.id))])
    #expect(ReviewStep.stalledProjects.finding(in: planned, for: WeeklyReview(week: thursday.monday)) == nil)
}

@Test func aRoutineWithoutDaysThatIsNotDoneForFourWeeksNeedsAttention() {
    let w = World(), planned = action("next", on: thursday.adding(3), .project(w.project.id))
    func gaps(
        _ status: Routine.Status = .active, days: RoutineDays = .none, madeBefore age: Int = 28, doneBefore: Int? = nil,
        isOnAList: Bool = false, isPlanned: Bool = true
    ) -> [Gap] {
        let routine = Routine(
            id: RecordID(), goal: w.run.id, title: "Money check", status: status, days: days, createdOn: thursday.adding(-age))
        let done = doneBefore.map { action("Money check", on: thursday.adding(-$0), done: thursday.adding(-$0), .routine(routine.id)) }
        let open = !isOnAList ? [] : [action("Money check", on: thursday, .routine(routine.id))]
        return w.life((isPlanned ? [planned] : []) + open, lastDone: done.map { [$0] } ?? [], routines: [routine])
            .gaps(.standingStill).filter { if case .idleRoutine = $0 { true } else { false } }
    }
    #expect(gaps().map(\.reason) == ["Never done"])
    #expect(gaps(madeBefore: 90, doneBefore: 28).map(\.reason) == ["Not done since 31 Dec"])
    #expect(gaps(madeBefore: 27).isEmpty, "a new one had no time to be done")
    #expect(gaps(madeBefore: 90, doneBefore: 27).isEmpty)
    #expect(gaps(.paused).isEmpty)
    #expect(gaps(days: .weekly(Weekdays(iso: [3]))).isEmpty, "it comes by itself, so Day shows it")
    #expect(gaps(isOnAList: true).isEmpty, "it is on a list")
    #expect(gaps(isPlanned: false).isEmpty, "the row of its Goal has a button already")
}

@Test func aGoalWithSomethingPlannedLaterInTheWeekIsNotDry() {
    let w = World(), saturday = thursday.adding(2), sunday = thursday.adding(3)
    func card(_ planned: Day?, on day: Day = thursday, _ more: [Action] = [], routines: [Routine] = []) -> DayPlan.GoalCard {
        let next = planned.map { action("Long run", on: $0, .project(w.project.id)) }
        let life = w.life(more + [next].compactMap { $0 }, routines: routines)
        return DayPlan(DaySnapshot(life: life, day: day, entry: DailyEntry(date: day))).cards.first { $0.goal == w.run }!
    }
    func isCalm(_ card: DayPlan.GoalCard, _ status: String) -> Bool { !card.isDry && card.status == status }
    func isDry(_ card: DayPlan.GoalCard, _ status: String) -> Bool { card.isDry && card.status == status }
    #expect(isCalm(card(saturday), "Nothing today, next on Sat"))
    #expect(isCalm(card(sunday, [action("Warm up", on: saturday, .project(w.project.id))]), "Nothing today, next on Sat"))
    #expect(isCalm(card(thursday), "1 today"))
    let weekly = Routine(
        id: RecordID(), goal: w.run.id, title: "Easy run", status: .active, days: .weekly(Weekdays(iso: [6])), createdOn: thursday)
    #expect(isCalm(card(nil, routines: [weekly]), "Nothing today, next on Sat"), "what a Routine will bring is planned")
    var details = Action.Details()
    details.waitingSince = thursday
    let waits = Action(
        title: try! Title("Ask the coach"), doDate: saturday, priority: .p2, link: .project(w.project.id), details: details)
    #expect(isCalm(card(nil, [waits]), "Nothing today, next on Sat"))

    #expect(isDry(card(sunday.adding(1)), "Nothing today"), "Monday is another week")
    #expect(isCalm(card(sunday, on: saturday), "Nothing this day, next on Sun"))
    #expect(isDry(card(saturday, on: sunday), "Nothing this day"), "a day before the open one is not to come")
    #expect(isDry(card(sunday.adding(1), on: sunday), "Nothing this day"), "nothing of a week is after its Sunday")
    #expect(isDry(card(saturday, on: thursday.adding(-1)), "Nothing this day"), "a past day is a record")
}

@Test func theFirstProjectOfAnActionIsUnderAGoalThatIsNotOver() {
    let health = LifeAspiration(id: RecordID(), title: "Health", isActive: true)
    let old = LifeAspiration(id: RecordID(), title: "Old", isActive: false)
    func goal(_ title: String, _ status: Goal.Status) -> Goal {
        Goal(id: RecordID(), aspiration: health.id, title: title, target: thursday.adding(120), status: status, createdOn: thursday)
    }
    func project(_ goal: Goal, _ status: Project.Status) -> Project {
        Project(id: RecordID(), goal: goal.id, title: "Shoes", target: thursday.adding(30), status: status)
    }
    func first(_ aspirations: [LifeAspiration], _ goals: [Goal] = [], _ projects: [Project] = []) -> [FirstProject] {
        Alignment(aspirations: aspirations, goals: goals, projects: projects, routines: []).firstProjects
    }
    let walk = goal("Walk", .active), swim = goal("Swim", .notStarted), run = goal("Run", .completed)
    let planned = project(walk, .planned)
    #expect(first([old]).isEmpty)
    #expect(first([old, health], [run]) == [.addGoal(health)])
    #expect(
        first([health], [run, swim, walk], [planned, project(walk, .completed), project(walk, .onHold)])
            == [.activate(planned, walk), .addProject(walk), .addProject(swim)])
}

@Test func aRoutineWithoutAGoalIsUpkeep() {
    let w = World(), friday = thursday.adding(1), next = Day(iso: "2027-02-04")!
    func bins(_ status: Routine.Status = .active, days: [Int] = [4, 5], startsOn: Day? = nil) -> Routine {
        Routine(
            id: RecordID(), goal: nil, title: "Bins", status: status, days: .weekly(Weekdays(iso: days)), startsOn: startsOn,
            createdOn: thursday.adding(-90))
    }
    let weekly = bins(), today = action("Bins", .p2, .routine(weekly.id)), life = w.life([today], routines: [weekly])
    #expect(life.plannedCount(on: friday) == 1, "Move to counts what it will bring")
    #expect(life.planned(of: weekly).prefix(3).map(\.doDate) == [thursday, friday, next])
    #expect(life.planned(for: w.run).isEmpty && life.alignment.goal(servedBy: today) == nil)
    #expect(life.state(of: weekly) == .added)
    #expect(life.gaps == w.life().gaps, "it changes nothing for a Goal")
    let row = WeekPlan(
        WeekSnapshot(
            life: life, monday: thursday.monday, review: WeeklyReview(week: thursday.monday),
            days: Array(repeating: .init(), count: 7), trackers: [])
    ).rows.last
    #expect(row?.kind == .upkeep && row?.status == "2 planned")

    #expect(w.life(routines: [bins(.paused), bins(.dropped)]).actions.isEmpty)
    #expect(w.life(routines: [bins(startsOn: next)]).actions.first?.doDate == next)
    #expect(w.life(routines: [bins(days: [])]).gaps == w.life().gaps, "nor is it idle, because no Goal misses it")
    let gone = bins(.dropped)
    #expect(w.life(routines: [gone, weekly]).alignment.upkeepRoutines == [weekly, gone])
}

@Test func theReviewNamesProjectsAndRoutinesThatStandStill() {
    let w = World(), old = thursday.adding(-60)
    let routines = ["Money check", "Call home"].map {
        Routine(id: RecordID(), goal: w.sleep.id, title: $0, status: .active, createdOn: old)
    }
    let runs = Routine(id: RecordID(), goal: w.sleep.id, title: "Bed", status: .active, days: .weekly(Weekdays(iso: [1])), createdOn: old)
    let life = w.life(routines: routines + [runs])
    let finding = ReviewStep.stalledProjects.finding(in: life, for: WeeklyReview(week: thursday.monday))
    #expect(finding?.text == "1 Project with no next Action, 2 Routines that are not done")
    #expect(finding?.count == 3)
    func isAsked(_ weeksAgo: Int, isComplete: Bool) -> Bool {
        let review = WeeklyReview(week: thursday.monday.adding(-7 * weeksAgo), isComplete: isComplete)
        return ReviewStep.stalledProjects.finding(in: life, for: review) != nil
    }
    #expect([0, 1, 2].map { isAsked($0, isComplete: false) } == [true, true, false], "a late review still plans")
    #expect([0, 1].map { isAsked($0, isComplete: true) } == [true, false], "that week is as it was")
    #expect(life.gaps(.aspiration(w.health.id)).map(\.title) == ["Plan", "Run", "Money check", "Call home"], "after what has a target")
}

@Test func theNextStepOfAGoalIsTheNearestToAnAction() {
    let w = World()
    func project(_ title: String, _ target: String, _ status: Project.Status) -> Project {
        Project(id: RecordID(), goal: w.run.id, title: title, target: Day(iso: target)!, status: status)
    }
    func step(_ projects: [Project] = [], _ routines: [Routine] = [], _ actions: [Action] = []) -> NextStep {
        w.life(actions, projects: projects, routines: routines).nextStep(for: w.run)
    }
    let first = project("first", "2027-02-01", .active), second = project("second", "2027-03-01", .active)
    let planned = project("planned", "2027-01-30", .planned), held = project("held", "2027-01-30", .onHold)
    let paused = spanish(w, [1], .paused), bare = spanish(w, [])
    #expect(step([second, first, planned]) == .addAction(first))
    #expect(step([second, first], [], [action("late", on: thursday.adding(-1), .project(first.id))]) == .addAction(second))
    #expect(step([held, planned], [bare, paused]) == .activate(planned))
    #expect(step([held], [bare, paused]) == .setDays(bare))
    #expect(step([held], [paused]) == .activate(held))
    #expect(step([held]).title == "Activate held" && NextStep.resume(paused).title == "Resume \(paused.title)")
    #expect(step([project("done", "2027-01-30", .completed)], [paused]) == .resume(paused))
    #expect(step([project("gone", "2027-01-30", .dropped)]) == .addProject)
    #expect(step() == .addProject)
    #expect(w.life(projects: [project("other", "2027-02-01", .active)]).nextStep(for: w.sleep) == .addProject)
}

// MARK: Week

@Test func aWeekThatHasNotBegunShowsTheReviewOfThisOne() {
    let monday = thursday.monday
    #expect(WeeklyReview.week(with: monday.adding(7), today: thursday) == monday)
    #expect(WeeklyReview.week(with: monday, today: thursday) == monday)
    #expect(WeeklyReview.week(with: monday.adding(-7), today: thursday) == monday.adding(-7))
}

private func week(_ life: LifeData, _ monday: Day = thursday.monday, starred: [Int: [Action]] = [:]) -> WeekPlan {
    WeekPlan(
        WeekSnapshot(
            life: life, monday: monday, review: WeeklyReview(week: monday),
            days: (0..<7).map { .init(success: (starred[$0] ?? []).map(\.id)) }, trackers: []))
}

@Test func aWeekHasARowForEachGoalAndForWhatServesNone() {
    let w = World(), link = Action.Link.project(w.project.id), tuesday = thursday.adding(-2)
    let star = action("star", .p4, link), late = action("late", on: tuesday, link)
    let plan = week(
        w.life([
            star, late, action("first", .p1, link), action("did", on: tuesday, done: tuesday, link),
            action("upkeep", on: thursday.adding(2)),
        ]), starred: [3: [star]])
    #expect(plan.rows.count == 4, "two Goals, one aspiration without a Goal, and upkeep")
    let run = plan.rows[1]
    #expect(run.cells[1].done.map(\.title.text) == ["did"] && run.cells[1].missed.map(\.title.text) == ["late"])
    #expect(run.cells[3].overdue == [late] && run.cells[3].chips.map(\.title.text) == ["star", "first"])
    #expect(run.status == "1 done" && !run.needsAttention && run.lastDay == 3)
    #expect(plan.rows[0].status == "Nothing planned" && plan.rows[0].needsAttention)
    #expect(plan.rows[2].kind == .noGoal(w.home, .indigo))
    #expect(plan.rows[3].kind == .upkeep && plan.rows[3].lastDay == 5)
    #expect(week(w.life([]), thursday.monday.adding(-7)).rows[0].needsAttention == false, "a past week has no plan to miss")
    #expect(week(w.life([]), thursday.monday.adding(7)).rows[0].status == "Nothing planned")
}

@Test func aWeekDoesNotCountNothing() {
    let w = World(), link = Action.Link.project(w.project.id), tuesday = thursday.adding(-2)
    func run(_ monday: Day = thursday.monday, _ actions: Action...) -> WeekPlan.Row { week(w.life(actions), monday).rows[1] }
    let late = action("late", on: tuesday, link)
    #expect(run(thursday.monday, late, action("late too", on: tuesday, link)).status == "")
    #expect(run(thursday.monday, late, action("next", on: thursday.adding(1), link)).status == "1 planned")
    #expect(run(thursday.monday, action("did", on: tuesday, done: tuesday, link)).status == "1 done, nothing planned")
    #expect(run(thursday.monday.adding(-7)).status == "")
    #expect(week(w.life([])).rows[3].status == "", "Upkeep needs no plan")
    let ran = Tracker(name: "Ran", kind: .yesNo)
    #expect(TrackerSummary(tracker: ran.id, daysRecorded: 0, average: nil, yesDays: 0).text(for: ran) == "")
    #expect(TrackerSummary(tracker: ran.id, daysRecorded: 2, average: nil, yesDays: 0).text(for: ran) == "0 of 2")
}

@Test func aWeekKeepsTheActionsOfAGoalThatIsOver() throws {
    let w = World(), link = Action.Link.project(w.project.id), tuesday = thursday.adding(-2), last = thursday.monday.adding(-7)
    let actions = [
        action("did", on: tuesday, done: tuesday, link), action("late", on: tuesday, link), action("next", .p2, link),
        action("before", on: last, done: last, link),
    ]
    func run(_ status: Goal.Status, _ actions: [Action], _ monday: Day = thursday.monday) -> WeekPlan.Row? {
        let goal = Goal(
            id: w.run.id, aspiration: w.health.id, title: "Run", target: w.run.target, status: status, createdOn: w.run.createdOn)
        return week(w.life(actions, goals: [w.sleep, goal]), monday).rows.first {
            if case .goal(let shown, _, _) = $0.kind { shown == goal } else { false }
        }
    }
    let completed = try #require(run(.completed, actions))
    #expect(completed.status == "Completed, 1 done" && !completed.goesOn)
    #expect(completed.cells[3].overdue.map(\.title.text) == ["late"] && completed.cells[3].chips.map(\.title.text) == ["next"])
    let gone = Action(title: try! Title("let go"), doDate: thursday, priority: .p2, droppedOn: thursday, link: link)
    #expect(run(.dropped, [actions[0], gone])?.status == "Dropped, 1 done")
    #expect(run(.dropped, [actions[0], gone])?.needsAttention == false, "nothing to plan for it")
    #expect(run(.dropped, [gone]) == nil, "no row for a week without its Actions")
    #expect(run(.dropped, actions, last)?.status == "Dropped, 1 done", "an earlier week keeps them")
    #expect(run(.notStarted, [actions[2]])?.status == "Not started, 1 planned")
}

@Test func aWeekShowsWhatAPastDayLeftOpen() {
    let w = World(), tuesday = thursday.adding(-2)
    let moved = action("moved", on: thursday.adding(4), passed: [tuesday])
    let doneLate = action("done late", on: tuesday, done: thursday)
    let upkeep = week(w.life([moved, doneLate])).rows[3]
    #expect(Set(upkeep.cells[1].missed.map(\.title.text)) == ["moved", "done late"])
    #expect(upkeep.cells[3].done == [doneLate])
}

@Test func aCompleteReviewIsReadOnlyUntilReopened() {
    var review = WeeklyReview(week: thursday.monday)
    review.toggle(.pillars)
    review.complete()
    review.toggle(.pillars)
    review.write("late thought")
    #expect(review.done == [.pillars] && review.notes.isEmpty && review.isComplete)
    review.reopen()
    review.write("again")
    #expect(review.notes == "again")
}

// MARK: DuoCycle

@Test func aDuoCycleSaysWhatIsWrongWithIt() throws {
    let current = DuoCycle(start: Day(iso: "2027-01-04")!)
    let run = [DuoCycle.Priority(title: " Run ")]
    #expect(throws: DuoCycle.Invalid.unreadable(.notADate)) {
        try DuoCycle.new(start: "soon", today: thursday, priorities: run, existing: [])
    }
    #expect(throws: DuoCycle.Invalid.notAMonday(before: Day(iso: "2027-03-01")!)) {
        try DuoCycle.new(start: "2027-03-02", today: thursday, priorities: run, existing: [current])
    }
    #expect(throws: DuoCycle.Invalid.overlaps(current)) {
        try DuoCycle.new(start: "2027-02-22", today: thursday, priorities: run, existing: [current])
    }
    #expect(throws: DuoCycle.Invalid.noPriority) {
        try DuoCycle.new(start: "2027-03-01", today: thursday, priorities: [.init(title: " ")], existing: [current])
    }
    let next = try DuoCycle.new(start: "2027-03-01", today: thursday, priorities: run + [.init(title: "")], existing: [current])
    #expect(next.priorities == [.init(title: "Run")])
    #expect(current.range == "4 Jan – 28 Feb")
    #expect(DuoCycle.Invalid.overlaps(current).reason == "This overlaps the DuoCycle of 4 Jan – 28 Feb.")
    #expect(!current.isLocked(on: Day(iso: "2027-01-10")!) && current.isLocked(on: Day(iso: "2027-01-11")!))
}

@Test func aLaneCountsWhatWasDoneAndSaysWhenThePlanEnds() {
    let w = World(), link = Action.Link.project(w.project.id), first = Day(iso: "2027-01-05")!
    let cycle = DuoCycle(start: Day(iso: "2027-01-04")!, priorities: [.init(title: "8 km", goal: w.run.id, isAchieved: true)])
    let plan = CyclePlan(
        w.life([
            action("a", on: first, done: first, link), action("b", on: thursday.adding(8), link),
            action("after the cycle", on: Day(iso: "2027-04-01")!, link),
        ]), cycle)
    let lane = plan.priorities[0].lane!
    #expect(lane.weeks.map(\.done) == [1, 0, 0, 0])
    #expect(lane.planned.map(\.title.text) == ["b"] && lane.warning == "Nothing from 5 Feb to 1 Apr")
    #expect(lane.targets == [w.project] && plan.achieved == 1)
    #expect(plan.others.map(\.goal) == [w.sleep] && plan.others[0].warning == "Nothing planned")
}

@Test func aPriorityCanNameAGoalThatIsNotStarted() {
    let w = World()
    func goal(_ title: String, _ status: Goal.Status) -> Goal {
        Goal(
            id: RecordID(), aspiration: w.health.id, title: title, target: Day(iso: "2027-10-31")!, status: status,
            createdOn: thursday)
    }
    let (swim, done, dropped) = (goal("Swim", .notStarted), goal("Done", .completed), goal("Dropped", .dropped))
    let life = w.life(goals: [swim, done, w.run, dropped])

    #expect(life.alignment.goalsToChoose() == [w.run, swim], "active ones first, and none that is over")
    #expect(life.alignment.goalsToChoose(with: done.id) == [w.run, swim, done], "the one it has stays")
    let cycle = DuoCycle(start: Day(iso: "2027-01-04")!, priorities: [.init(title: "Swim", goal: swim.id)])
    #expect(CyclePlan(life, cycle).priorities[0].lane?.warning == "Not started")
}

@Test func aWeeklyReviewListsWhatWasDoneByGoal() {
    let w = World(), monday = thursday.monday
    let run = Routine(id: RecordID(), goal: w.sleep.id, title: "In bed by ten", status: .active, days: .none, createdOn: thursday)
    func on(_ day: Int, _ title: String, _ link: Action.Link = .none) -> Action {
        action(title, on: monday, done: monday.adding(day), link)
    }
    let life = w.life(
        [
            on(2, "Long run", .project(w.project.id)), on(0, "Easy run", .project(w.project.id)),
            on(3, "Easy run", .project(w.project.id)), on(1, "Call the bank"), on(-1, "Last week"),
            action("Still open", on: monday, .project(w.project.id)),
        ] + (0..<4).map { on($0, "In bed by ten", .routine(run.id)) }, routines: [run])
    let week = WeekSnapshot(
        life: life, monday: monday, review: WeeklyReview(week: monday), days: Array(repeating: .init(), count: 7), trackers: [])
    #expect(week.doneWork.map(\.goal?.title) == ["Sleep", "Run", nil], "Upkeep is last")
    #expect(week.doneWork[0].lines.map { [$0.title, $0.when] } == [["In bed by ten", "4 days"]])
    #expect(week.doneWork[1].lines.map { [$0.title, $0.when] } == [["Easy run", "Mon, Thu"], ["Long run", "Wed"]])
    #expect(week.doneCount == 8)
}

@Test func aWeekSaysWhatItsReviewHasToRead() {
    func written(_ notes: String, _ reflections: Int) -> String {
        let monday = thursday.monday
        let days = (0..<7).map { WeekSnapshot.DayRecord(reflection: $0 < reflections ? "Slept well." : "") }
        return WeekSnapshot(
            life: World().life(), monday: monday, review: WeeklyReview(week: monday, notes: notes), days: days, trackers: []).written
    }
    #expect(written("", 0) == "" && written("", 3) == "3 reflections")
    #expect(written("The kids laughed.", 0) == "Notes" && written("The kids laughed.", 1) == "Notes, 1 reflection")
}

@Test func planningNextWeekLeadsToWhatHasNothingPlannedThere() {
    let w = World(), this = thursday.monday, next = this.adding(7), link = Action.Link.project(w.project.id)
    func finding(_ life: LifeData, _ week: Day) -> ReviewStep.Finding? { ReviewStep.planNextWeek.finding(in: life, for: WeeklyReview(week: week)) }
    let bare = w.life([action("late", on: thursday.adding(-2), link), action("today", on: thursday, link)])
    #expect(finding(bare, this) == .init(place: .week(next), count: 2, text: "2 Goals with nothing planned"))
    let sleep = Routine(
        id: RecordID(), goal: w.sleep.id, title: "In bed by ten", status: .active, days: .weekly(Weekdays(iso: [3])), createdOn: thursday)
    let half = w.life([action("later", on: next.adding(9), link)], routines: [sleep])
    #expect(finding(half, this)?.text == "1 Goal with nothing planned", "what a Routine will bring is planned")
    let full = w.life([action("next", on: next.adding(6), link)], routines: [sleep])
    #expect(finding(full, this) == .init(place: .week(next), count: 0, text: "Open 1–7 February"))
    // On a Monday, the review of the week before plans the week that has just begun.
    #expect(finding(bare, this.adding(-7))?.place == .week(this))
    #expect(finding(bare, this.adding(-7))?.count == 1, "what is late is on today’s list")
    #expect(finding(bare, this.adding(-14)) == nil, "that week is over")

    for life in [bare, half, full] {
        for monday in [this, next] {
            let week = WeekSnapshot(
                life: life, monday: monday, review: WeeklyReview(week: monday), days: Array(repeating: .init(), count: 7),
                trackers: [])
            let marked = WeekPlan(week).rows.filter(\.needsAttention).compactMap {
                if case .goal(let goal, _, _) = $0.kind { goal } else { nil }
            }
            #expect(marked == life.unplannedGoals(in: monday), "Week marks the ones that are counted")
        }
    }
}

// MARK: Year

@Test func aMonthOfATrackerSaysHowManyDaysItIsFrom() {
    func words(_ kind: Tracker.Kind, days: Int, average: String? = nil, yes: Int? = nil) -> [String] {
        let tracker = Tracker(name: "It", kind: kind)
        let summary = TrackerSummary(tracker: tracker.id, daysRecorded: days, average: average, yesDays: yes)
        let month = YearSnapshot.TrackerYear.Month(summary: summary, average: average.flatMap(Double.init))
        let year = YearSnapshot.TrackerYear(summary: summary, months: Array(repeating: month, count: 12))
        return [year.words(for: 2, tracker), month.isFromFewDays ? "pale" : ""]
    }
    #expect(words(.yesNo, days: 2, yes: 1) == ["March, 1 of 2 days", "pale"])
    #expect(words(.yesNo, days: 1, yes: 0) == ["March, 0 of 1 day", "pale"])
    #expect(words(.number(unit: "h", decimals: 1), days: 25, average: "7") == ["March, 7.0 h, average of 25 days", ""])
    #expect(words(.scale, days: 7, average: "3.3") == ["March, 3.3 of 5, average of 7 days", ""])
    #expect(words(.scale, days: 6, average: "3.3") == ["March, 3.3 of 5, average of 6 days", "pale"])
    #expect(words(.scale, days: 1, average: "4") == ["March, 4 of 5, from 1 day", "pale"])
    #expect(words(.scale, days: 0) == ["March, nothing recorded", "pale"])
}

@Test func aYearPlacesEveryGoalAndTheDuoCyclesThatFit() {
    let w = World(), health = w.health.id
    func goal(_ title: String, _ target: String, _ status: Goal.Status) -> Goal {
        Goal(id: RecordID(), aspiration: health, title: title, target: Day(iso: target)!, status: status, createdOn: Day(iso: "2026-12-14")!)
    }
    let cycle = DuoCycle(start: Day(iso: "2027-01-04")!, priorities: [.init(title: "x")])
    let old = DuoCycle(start: Day(iso: "2026-01-05")!, priorities: [.init(title: "x", isAchieved: true)])
    let life = w.life(
        goals: [
            goal("late", "2027-01-12", .active), goal("next year", "2028-02-01", .active), w.run,
            goal("someday", "2027-10-31", .notStarted), goal("check", "2027-01-29", .completed),
            goal("dropped", "2027-05-01", .dropped),
        ], duoCycles: [cycle, old])
    let year = YearPlan(life, year: 2027)
    let marks = year.rows[0].marks
    #expect(marks.map(\.goal.title) == ["late", "Run", "next year", "someday", "check"])
    #expect(marks[0].label == "Due 12 Jan, 16 days late" && marks[0].shape == .late(thursday))
    #expect(marks[1].shape == .ribbon(from: thursday, to: w.run.target))
    #expect(marks[1].label == "30 Jun, after 2 more DuoCycles")
    #expect(marks[2].shape == .ribbon(from: thursday, to: Day(iso: "2027-12-31")!))
    #expect(marks[2].label.hasPrefix("1 Feb 2028"))
    #expect(marks[3].label == "31 Oct, Not started, after 4 more DuoCycles")
    #expect(year.rows[0].status == "3 active, 1 completed" && year.rows[1].needsAttention)
    #expect(year.slots.map(\.start.short) == ["4 Jan", "1 Mar", "26 Apr", "21 Jun", "16 Aug", "11 Oct"])
    #expect(year.freeSlots == 5 && year.slots[0].kind == .current)
    let past = YearPlan(life, year: 2026)
    #expect(past.slots.map(\.kind) == [.past(achieved: 1, of: 1)] && past.rows[0].marks.isEmpty)
}

@Test func aYearHasTheDaysThatTheCalendarSets() {
    let w = World(), march = Day(iso: "2027-03-12")!
    func one(_ title: String, _ priority: Priority, on day: Day, due: Day? = nil, _ link: Action.Link = .none, done: Day? = nil) -> Action {
        var details = Action.Details()
        details.deadline = due
        return Action(id: RecordID(), title: try! Title(title), doDate: day, priority: priority, completedOn: done, link: link, details: details)
    }
    let routine = Routine(id: RecordID(), goal: w.run.id, title: "Class", status: .active, createdOn: thursday)
    let life = w.life(
        [
            one("Taxes", .p1, on: thursday, due: Day(iso: "2027-04-15")!), one("Mum arrives", .scheduled, on: march),
            one("Race", .scheduled, on: march.adding(9), due: march.adding(9), .project(w.project.id)),
            one("Dentist", .scheduled, on: thursday), one("Plain", .p1, on: march), one("Was", .scheduled, on: march, done: thursday),
            one("Class", .scheduled, on: march, .routine(routine.id)), one("Later", .scheduled, on: Day(iso: "2028-01-05")!),
        ], routines: [routine])
    let dates = YearPlan(life, year: 2027).fixedDates
    #expect(dates.map { "\($0.action.title.text), \($0.when)" } == ["Mum arrives, 12 Mar", "Race, 21 Mar", "Taxes, due 15 Apr"])
    #expect(dates.map(\.hue) == [nil, life.alignment.hue(of: w.run), nil])
    #expect(YearPlan(life, year: 2028).fixedDates.map(\.action.title.text) == ["Later"])
    #expect(YearPlan(life, year: 2026).fixedDates.isEmpty)
}

@Test func aNewDuoCycleFitsWhereNoOtherHasADay() {
    let w = World()
    func cycles(_ starts: String...) -> [DuoCycle] { starts.map { DuoCycle(start: Day(iso: $0)!, priorities: [.init(title: "x")]) } }
    func free(_ life: LifeData, _ year: Int) -> [String] {
        YearPlan(life, year: year).slots.filter { $0.kind == .free }.map(\.start.iso)
    }
    // Today is 28 January. Eight weeks fit between the current one and that of 26 April, and not after it before
    // the one of 5 July. The last one reaches into the next year.
    let life = w.life(duoCycles: cycles("2027-11-22", "2027-01-04", "2027-07-05", "2027-04-26"))
    #expect(free(life, 2027) == ["2027-03-01", "2027-08-30"])
    #expect(YearPlan(life, year: 2027).slots.map(\.start.iso) == [
        "2027-01-04", "2027-03-01", "2027-04-26", "2027-07-05", "2027-08-30", "2027-11-22",
    ])
    #expect(free(life, 2028).first == "2028-01-17")
    #expect(life.pastDuoCycles.isEmpty && w.life(duoCycles: cycles("2026-10-05", "2026-02-02")).pastDuoCycles.map(\.start.iso)
        == ["2026-02-02", "2026-10-05"])
    #expect(cycles("2026-11-23")[0].range(today: thursday) == "23 Nov – 17 Jan")
    #expect(cycles("2026-01-05")[0].range(today: thursday) == "5 Jan – 1 Mar 2026")
    #expect((life.duoCycle?.start.iso, life.nextDuoCycle?.start.iso) == ("2027-01-04", "2027-04-26"))
    #expect(life.nextDuoCycleStart.iso == "2028-01-17", "after the last one that is planned")
    #expect(w.life(duoCycles: cycles("2026-10-05")).nextDuoCycleStart.iso == "2027-02-01", "never in the past")
    #expect(w.life().nextDuoCycleStart.iso == "2027-02-01")
}

@Test func aDuoCycleMovesUntilItBegins() throws {
    let current = DuoCycle(start: Day(iso: "2027-01-04")!, priorities: [.init(title: "Now")])
    let next = DuoCycle(start: Day(iso: "2027-03-01")!, priorities: [.init(title: "Next")])
    let all = [current, next]

    var moved = next
    try moved.replan(start: "8 March", today: thursday, priorities: [.init(title: "Later")], existing: all)
    #expect(moved.start.iso == "2027-03-08" && moved.priorities == [.init(title: "Later")], "it does not overlap itself")
    #expect(throws: DuoCycle.Invalid.overlaps(current)) {
        try moved.replan(start: "1 February", today: thursday, priorities: next.priorities, existing: all)
    }
    var begun = current
    try begun.replan(start: "2027-05-03", today: thursday, priorities: [.init(title: "Still now")], existing: all)
    #expect(begun.start == current.start && begun.priorities == [.init(title: "Still now")])
    #expect(!next.isAhead(of: next.start) && next.isAhead(of: next.start.adding(-1)))
}

@Test func theFirstYearSaysFromWhichWeekItsReviewsCount() {
    func reviews(_ weeks: Int, since: Day? = nil) -> String {
        let life = LifeData(today: thursday, alignment: Alignment(aspirations: [], goals: [], projects: [], routines: []), actions: [])
        let year = YearSnapshot(
            life: life, review: AnnualReview(year: 2026), actionsCompleted: 0, goalsCompleted: [], reviewsCompleted: 28,
            weeks: weeks, weeksSince: since, trackers: [])
        return year.reviews.map { [$0.count, $0.since].compactMap { $0 }.joined(separator: ", ") } ?? "none"
    }
    #expect(reviews(40, since: Day(iso: "2026-03-30")!) == "28 of 40, since 30 Mar")
    #expect(reviews(52) == "28 of 52")
    #expect(reviews(0) == "none", "the year before had nothing to review")
}

@Test func aYearCountsPrioritiesOnlyOnceTheirDuoCycleBegins() {
    let current = DuoCycle(start: Day(iso: "2027-01-04")!, priorities: [.init(title: "a", isAchieved: true), .init(title: "b")])
    let next = DuoCycle(start: Day(iso: "2027-03-01")!, priorities: [.init(title: "c")])
    let year = YearSnapshot(
        life: World().life(duoCycles: [current, next]), review: AnnualReview(year: 2027), actionsCompleted: 0, goalsCompleted: [],
        reviewsCompleted: 0, weeks: 52, trackers: [])
    #expect(year.begunCycles == [current] && year.priorities.map(\.title) == ["a", "b"])
}

@Test func aGoalThatWaitsIsOfferedBeforeANewOne() {
    let w = World()
    func dinners(_ title: String, _ target: String, _ status: Goal.Status) -> Goal {
        Goal(id: RecordID(), aspiration: w.home.id, title: title, target: Day(iso: target)!, status: status, createdOn: Day(iso: "2026-12-14")!)
    }
    let late = dinners("Later", "2027-12-01", .notStarted), soon = dinners("Sooner", "2027-05-01", .notStarted)
    let waiting = w.life(goals: [w.run, late, soon])
    #expect(waiting.alignment.nextGoal(of: w.home.id) == soon)
    #expect(waiting.gaps.last?.reason == "Not started: Sooner")
    let dropped = w.life(goals: [w.run, dinners("Gone", "2027-05-01", .dropped)])
    #expect(dropped.alignment.nextGoal(of: w.home.id) == nil && dropped.gaps.last?.reason == "No active Goal")
}

@Test func aLifeAspirationWithNoGoalAheadCanRestInstead() {
    let w = World()
    func settled(by status: Goal.Status) -> [String] {
        let party = Goal(
            id: RecordID(), aspiration: w.home.id, title: "Party", target: Day(iso: "2027-05-01")!, status: status,
            createdOn: Day(iso: "2026-12-14")!)
        let life = w.life(goals: [w.run, party])
        return life.gaps.filter(life.isSettledByResting).map(\.title)
    }
    #expect(settled(by: .dropped) == ["Home"], "and not Run, which has nothing planned")
    #expect(settled(by: .completed) == ["Home"])
    #expect(settled(by: .notStarted).isEmpty, "that one is what comes next")
}

@Test(arguments: [
    ("2027-05-01", "2027-05-01"), (" 1 May 2027 ", "2027-05-01"), ("May 1, 2027", "2027-05-01"), ("1st may", "2027-05-01"),
    ("Sat, 1 May", "2027-05-01"), ("28 Jan", "2027-01-28"), ("27 jan", "2028-01-27"), ("29 Feb", "2028-02-29"),
    ("3 Sept 2028", "2028-09-03"), ("Today", "2027-01-28"), ("tomorrow", "2027-01-29"),
]) func aDateIsReadAsPeopleWriteIt(text: String, iso: String) {
    #expect((try? Day(written: text, today: thursday))?.iso == iso)
}
@Test(arguments: [
    "", "soon", "May", "May 2027", "0 May", "2027-13-01", "2027-05-00", "1 May 27", "1 Ma", "01/05/2027", "2027-5-1", "1 May 2027 noon", "7 5", "th", "next",
    "next May", "last Thursday", "next next Thursday", "Thursday next", "Thursday noon",
])
func whatIsNoClearDateIsRefused(text: String) {
    #expect(throws: Day.Unreadable.notADate) { try Day(written: text, today: thursday) }
}
@Test(arguments: [
    ("31 feb", "February has no 31st."), ("Feb 30, 2028", "February has no 30th."), ("2027-02-31", "February has no 31st."),
    ("Wed, 31 April", "April has no 31st."), ("32 May", "May has no 32nd."), ("43 may 2027", "May has no 43rd."),
    ("29 Feb 2027", "February 2027 has no 29th."), ("2100-02-29", "February 2100 has no 29th."),
])
func aDayThatItsMonthDoesNotHaveIsNamed(text: String, reason: String) throws {
    let why = #expect(throws: Day.Unreadable.self) { try Day(written: text, today: thursday) }
    #expect(why?.reason == reason)
}

private func spanish(_ w: World, _ days: [Int], _ status: Routine.Status = .active) -> Routine {
    Routine(id: RecordID(), goal: w.run.id, title: "Spanish", status: status, days: .weekly(Weekdays(iso: days)), createdOn: thursday)
}
private func routineLife(_ w: World, _ routine: Routine, _ actions: [Action] = []) -> LifeData {
    LifeData(
        today: thursday,
        alignment: Alignment(aspirations: [w.health], goals: [w.run, w.sleep], projects: [], routines: [routine]),
        actions: actions)
}

@Test func aRoutineIsExpectedOnItsComingDays() {
    let w = World(), routine = spanish(w, [1, 4])
    let moved = action("Moved here", on: thursday.adding(4), Action.Link.routine(routine.id))
    let life = routineLife(w, routine, [moved])
    let days = life.planned(for: w.run).prefix(3)
    #expect(days.map { thursday.days(until: $0.doDate) } == [4, 7, 11])
    #expect(days.map(\.isExpected) == [false, true, true])
    #expect(life.actions == again(life).actions, "the same ids each time")
    #expect(!life.gaps.contains(.unplannedGoal(w.run)))
    #expect(routineLife(w, spanish(w, [1, 4], .paused)).actions.isEmpty)
    #expect(routineLife(w, spanish(w, [])).actions.isEmpty)
}
@Test func nothingIsExpectedBeforeAStart() {
    let w = World(), monday = Day(iso: "2027-02-01")!, march = Day(iso: "2027-03-01")!
    func life(_ status: Goal.Status, goal: Day? = nil, routine own: Day? = nil) -> (LifeData, Routine) {
        let goal = Goal(
            id: w.run.id, aspiration: w.health.id, title: "Spanish", target: w.run.target, status: status, createdOn: thursday,
            startsOn: goal)
        let routine = Routine(
            id: RecordID(), goal: goal.id, title: "Lesson", status: .active, days: .weekly(Weekdays(iso: [1])), startsOn: own,
            createdOn: thursday)
        return (w.life(goals: [goal], routines: [routine]), routine)
    }
    func first(_ life: LifeData) -> Day? { life.actions.map(\.doDate).min() }
    let (running, _) = life(.active)
    #expect(first(running) == monday)
    let (later, itself) = life(.active, routine: march)
    #expect(first(later) == march)
    #expect(later.state(of: itself).text == "Starts 1 Mar")
    let (waiting, lesson) = life(.notStarted, goal: march)
    #expect(first(waiting) == march)
    #expect(waiting.state(of: lesson) == .starts(march))
    #expect(first(life(.notStarted, goal: monday, routine: march).0) == march, "the later of the two")
    #expect(first(life(.notStarted).0) == nil)
    #expect(first(life(.dropped, goal: march).0) == nil)
    let (begun, _) = life(.active, goal: thursday.adding(-3), routine: thursday.adding(-1))
    #expect(first(begun) == monday)
}

@Test func aGoalThatStartsLaterSaysWhen() {
    let w = World(), march = Day(iso: "2027-03-01")!
    let spanish = Goal(
        id: RecordID(), aspiration: w.home.id, title: "Spanish", target: Day(iso: "2027-09-30")!, status: .notStarted, createdOn: thursday,
        startsOn: march)
    let sooner = Goal(
        id: RecordID(), aspiration: w.home.id, title: "Paint", target: Day(iso: "2027-04-30")!, status: .notStarted, createdOn: thursday)
    let lesson = Routine(
        id: RecordID(), goal: spanish.id, title: "Lesson", status: .active, days: .weekly(Weekdays(iso: [1])), createdOn: thursday)
    let life = w.life(goals: [w.run, sooner, spanish], routines: [lesson])
    #expect(life.gaps(.aspiration(w.home.id)).map(\.reason) == ["Starts 1 Mar: Spanish"], "it begins before one with no day")
    let cycle = DuoCycle(start: march, priorities: [.init(title: "Speak", goal: spanish.id)])
    let lane = CyclePlan(life, cycle).priorities[0].lane
    #expect(lane?.warning == "Starts 1 Mar" && lane?.start == march)
    let mark = YearPlan(life, year: 2027).rows.flatMap(\.marks).first { $0.goal == spanish }
    #expect(mark?.shape == .outline(from: march, to: spanish.target))
    #expect(mark?.label.hasPrefix("30 Sep, Starts 1 Mar") == true)
    let week = WeekPlan(
        WeekSnapshot(life: life, monday: march, review: WeeklyReview(week: march), days: Array(repeating: .init(), count: 7), trackers: []))
    let row = week.rows.first { if case .goal(let goal, _, _) = $0.kind { goal == spanish } else { false } }
    #expect(row?.status == "Starts 1 Mar, 1 planned" && row?.needsAttention == false)
}

@Test func aGoalWithARoutineOnItsDaysIsPlannedToTheEndOfTheDuoCycle() {
    let w = World(), cycle = DuoCycle(start: Day(iso: "2027-01-04")!, priorities: [.init(title: "Speak", goal: w.run.id)])
    func warning(_ routine: Routine, _ actions: [Action] = []) -> String? {
        CyclePlan(routineLife(w, routine, actions), cycle).priorities[0].lane!.warning
    }
    let byHand = spanish(w, [])
    #expect(warning(spanish(w, [2])) == nil)
    #expect(warning(byHand, [action("today", .p2, Action.Link.routine(byHand.id))]) == "Nothing planned after today")
    #expect(routineLife(w, spanish(w, [2])).planned(of: spanish(w, [2])).isEmpty, "another Routine")
}
@Test func aMonthlyRoutineComesOnItsDayAndOnTheLastOneOfAShorterMonth() {
    let w = World()
    func monthly(_ day: Int) -> Routine {
        Routine(id: RecordID(), goal: w.run.id, title: "Pay rent", status: .active, days: .monthly(MonthDay(day)!), createdOn: thursday)
    }
    func coming(_ day: Int) -> [String] {
        let rent = monthly(day)
        return routineLife(w, rent).planned(of: rent).map(\.doDate.iso)
    }
    #expect(coming(1).prefix(3) == ["2027-02-01", "2027-03-01", "2027-04-01"])
    #expect(coming(31).prefix(4) == ["2027-01-31", "2027-02-28", "2027-03-31", "2027-04-30"])
    #expect(coming(30).prefix(3) == ["2027-01-30", "2027-02-28", "2027-03-30"], "once a month, also where the month is longer")
    #expect(MonthDay(29)!.falls(on: Day(iso: "2028-02-29")!) && !MonthDay(30)!.falls(on: Day(iso: "2028-02-28")!))
    #expect(MonthDay(0) == nil && MonthDay(32) == nil)

    let rent = monthly(28), first = Day(iso: "2027-02-01")!
    let missed = action("December", on: Day(iso: "2026-12-28")!, .routine(rent.id))
    #expect(routineLife(w, rent, [missed]).overdue == [missed], "until it comes again")
    #expect(routineLife(w, rent, [missed, action("January", .p2, .routine(rent.id))]).overdue.isEmpty)
    #expect(routineLife(w, monthly(1)).plannedCount(on: first) == 1 && !routineLife(w, rent).isUnplanned(w.run))
    #expect(w.life(projects: [], routines: [rent]).nextStep(for: w.run) == .addProject, "it has its day")
}

@Test(arguments: [(1, "every month on day 1"), (30, "every month on day 30, or its last day"), (31, "every month on its last day")])
func aDayOfTheMonthIsNamed(day: Int, summary: String) { #expect(RoutineDays.monthly(MonthDay(day)!).summary == summary) }

private func again(_ life: LifeData) -> LifeData {
    LifeData(today: life.today, alignment: life.alignment, actions: life.actions.filter { !$0.isExpected })
}

@Test func onlyTheLastMissedDayOfARoutineIsOverdue() {
    let w = World(), routine = spanish(w, [1, 2, 3, 4, 5, 6, 7])
    func missed(_ days: Int) -> Action { action("missed \(days)", on: thursday.adding(-days), Action.Link.routine(routine.id)) }
    #expect(routineLife(w, routine, [missed(2), missed(1)]).overdue.map(\.title.text) == ["missed 1"])
    #expect(routineLife(w, routine, [missed(2), missed(1), missed(0)]).overdue.isEmpty)
    let byHand = spanish(w, [])
    let old = action("old", on: thursday.adding(-3), Action.Link.routine(byHand.id)), new = action("new", .p2, Action.Link.routine(byHand.id))
    #expect(routineLife(w, byHand, [old, new]).overdue == [old])
}

@Test(arguments: [([1, 2, 3, 4, 5, 6, 7], "every day"), ([5, 4, 3, 2, 1], "Monday to Friday"), ([4, 1], "Mon, Thu"), ([], "")])
func weekdaysAreNamedInShort(days: [Int], summary: String) { #expect(Weekdays(iso: days).summary == summary) }

@Test func whatIsLeftToDoIsCountedTheSameOnEveryScreen() {
    let w = World(), link = Action.Link.project(w.project.id), cycle = DuoCycle(start: Day(iso: "2027-01-04")!)
    let late = [action("late", on: thursday.adding(-2), link), action("later", on: thursday.adding(-1), link)]
    let ahead = [action("today", .p2, link), action("soon", on: thursday.adding(3), link), action("in March", on: thursday.adding(40), link)]
    var details = Action.Details()
    details.waitingSince = thursday.adding(-4)
    let waits = Action(title: try! Title("waits"), doDate: thursday.adding(-4), priority: .p2, link: link, details: details)
    let cases: [([Action], next: String?, short: String, long: String)] = [
        ([], nil, "", ""), ([ahead[0]], "today", "", ""), (ahead, "today", "+2", "and 2 more"),
        (ahead + [late[0]], "today", "+2, 1 overdue", "and 2 more, 1 overdue"),
        ([ahead[0]] + late, "today", "+2 overdue", "and 2 overdue"), ([late[0]], "late", "", ""),
        (late, "late", "+1 overdue", "and 1 more overdue"), ([ahead[0], waits], "waits", "+1", "and 1 more"),
    ]
    for (actions, next, short, long) in cases {
        let life = w.life(actions, goals: [w.run]), inProject = life.work(in: w.project)
        #expect(CyclePlan(life, cycle).others[0].work == inProject, "DuoCycle has what the Project has")
        #expect(inProject.next?.title.text == next)
        #expect(inProject.rest(isShort: true).more + inProject.rest(isShort: true).overdue == short)
        #expect(inProject.rest().more + inProject.rest().overdue == long)
    }
}
@Test func aProjectListsWhatIsOpenAndAllThatIsDone() {
    let w = World(), link = Action.Link.project(w.project.id), long = thursday.adding(-200)
    let now = action("now", .p2, link), late = action("late", on: thursday.adding(-1), link)
    let done = action("done", on: thursday, done: thursday, link), ago = action("ago", on: long, done: long, link)
    let life = w.life([now, late, done, action("of none", .p2)], goals: [w.run])
    // The server's copy of one is older than the app's.
    let older = Action(id: done.id, title: done.title, doDate: done.doDate, priority: done.priority, link: link)
    let (work, over) = life.actions(in: w.project.id, stored: [ago, older, now])
    #expect(work.ahead == [now] && work.overdue == [late] && over == [done, ago])
}
@Test func aRoutineIsNoLongCountOfWhatIsLeft() {
    let w = World(), routine = spanish(w, [1, 2, 3, 4, 5, 6, 7])
    let missed = (1...3).map { action("missed", on: thursday.adding(-$0), Action.Link.routine(routine.id)) }
    let work = routineLife(w, routine, missed).work(for: w.run)
    #expect(work.next?.isExpected == true && work.rest().more.isEmpty)
    #expect(work.rest().overdue == "and 1 overdue", "it has come again since the others")
}
@Test func aLaneKnowsWhatIsPlannedAfterTheDuoCycle() {
    let w = World(), link = Action.Link.project(w.project.id), cycle = DuoCycle(start: Day(iso: "2027-01-04")!)
    func warning(_ actions: Action...) -> String? { CyclePlan(w.life(actions, goals: [w.run]), cycle).others[0].warning }
    let march = action("march", on: Day(iso: "2027-03-09")!, link)
    #expect(warning() == "Nothing planned" && warning(march) == "Nothing before 9 Mar")
    #expect(warning(action("now", .p2, link), march) == "Nothing from today to 9 Mar")
}

@Test func aLaneStartsWhenItsGoalWasCreated() {
    let w = World(), cycle = DuoCycle(start: Day(iso: "2027-01-04")!, priorities: [.init(title: "Speak")])
    func lane(createdOn day: String, _ actions: [Action] = []) -> CyclePlan.Lane {
        let goal = Goal(
            id: w.run.id, aspiration: w.health.id, title: "Run", target: w.run.target, status: .active,
            createdOn: Day(iso: day)!)
        return CyclePlan(w.life(actions, goals: [goal]), cycle).others[0]
    }
    let old = lane(createdOn: "2026-12-14")
    #expect(old.weeks.map(\.index) == [0, 1, 2, 3] && old.start == cycle.start)
    let new = lane(createdOn: "2027-01-28")
    #expect(new.weeks.isEmpty && new.start == thursday)
    #expect(lane(createdOn: "2027-01-18").weeks.map(\.index) == [2, 3])
    let run = action("run", done: Day(iso: "2027-01-12")!, .project(w.project.id))
    let worked = lane(createdOn: "2027-01-28", [run])
    #expect(worked.weeks == [.init(index: 1, done: 1)] && worked.start.iso == "2027-01-11")
}

// MARK: Knowledge

@Test func topicsAreGroupedByWhatUsesThem() {
    let w = World()
    let running = Topic(title: "running"), idle = Topic(title: "Idle"), house = Topic(title: "House")
    let goal = Goal(
        id: RecordID(), aspiration: w.health.id, title: "Run", target: thursday, status: .active,
        topics: [running.id, house.id], createdOn: thursday)
    let task = Action(title: try! Title("t"), doDate: thursday, priority: .p1, topics: [idle.id])
    let both = NeuroBit(title: "Book", kind: .note, topics: [running.id, house.id])
    let anika = Person(name: "Anika", topics: [running.id])
    let plan = TopicsPlan(
        w.life([task], goals: [goal, w.sleep], topics: [running, idle, house, Topic(title: "Resting")]),
        KnowledgeData(
            neuroBits: [both], people: [anika],
            interactions: [
                Interaction(person: anika.id, on: thursday.adding(-3), note: "Shoes\nand a race", topics: [house.id, running.id]),
                Interaction(person: anika.id, on: thursday, note: "", topics: [idle.id]),
                Interaction(person: anika.id, on: thursday, note: "Mum"),
            ]))
    #expect(plan.sections.map(\.id) == ["Feeding a Goal", "Open Actions only", "Resting"])
    #expect(plan.sections[0].rows.map(\.topic.title) == ["House", "running"])
    #expect(plan.cards.map(\.status) == ["1 NeuroBit, 1 person, 1 interaction to draw on"], "an item counts once")
    #expect(plan.sections.flatMap(\.rows).map(\.interactions) == [1, 1, 1, 0], "not those of its People")
    #expect(plan.withoutTopic == [w.sleep])
}

@Test func onlyCompletedMediaHasARating() {
    var book = NeuroBit(title: "Book", kind: .media(.viewing, rating: nil))
    book.rate(4)
    #expect(book.rating == nil)
    book.move(to: .completed)
    book.rate(4)
    #expect(book.rating == 4)
    book.move(to: .viewing)
    #expect(book.kind == .media(.viewing, rating: nil))
    #expect(NeuroBit(title: "x", kind: .note, url: "https://www.runningrewired.com/a").site == "runningrewired.com")
    #expect(NeuroBit.problem(withLink: "runningrewired") == "A link starts with http:// or https://")
    #expect(NeuroBit.problem(withLink: "") == nil && NeuroBit.problem(withLink: "https://a.b") == nil)
}

@Test func theOneNotSpokenToForLongestComesFirst() {
    let people = ["Ben", "Anika", "Zoe", "Cy"].map { Person(name: $0) }
    let data = KnowledgeData(
        neuroBits: [], people: people,
        interactions: [
            Interaction(person: people[0].id, on: thursday, note: ""),
            Interaction(person: people[0].id, on: thursday.adding(-80), note: ""),
            Interaction(person: people[2].id, on: thursday.adding(-20), note: ""),
        ])
    #expect(data.quietestFirst.map(\.name) == ["Anika", "Cy", "Zoe", "Ben"])
    #expect(data.interactions(with: people[0].id).map(\.on) == [thursday, thursday.adding(-80)])
    #expect([20, 57, 160].map(KnowledgeData.ago) == ["2 weeks ago", "8 weeks ago", "5 months ago"])
}

@Test func whatAPanelShowsStaysWhenAChangePutsAnotherFirst() {
    let people = ["Lena", "Tom"].map { Person(name: $0) }
    let spokeToTom = Interaction(person: people[1].id, on: thursday.adding(-70), note: "")
    var data = KnowledgeData(neuroBits: [], people: people, interactions: [spokeToTom])
    let shown = data.shown(RecordID<Person>?.none)
    #expect(shown == people[0].id, "the one not spoken to for the longest")
    data = KnowledgeData(
        neuroBits: [], people: people,
        interactions: [spokeToTom, Interaction(person: people[0].id, on: thursday, note: "")])
    #expect(data.shown(shown) == people[0].id)
    #expect(data.shown(RecordID<Person>()) == people[1].id, "a Person that is not there")

    var film = NeuroBit(title: "Film", kind: .media(.plan, rating: nil))
    let book = NeuroBit(title: "Book", kind: .media(.viewing, rating: nil)), note = NeuroBit(title: "A note", kind: .note)
    let bit = KnowledgeData(neuroBits: [note, book, film], people: [], interactions: []).shown(nil, in: .all)
    #expect(bit == film.id, "Plan comes first")
    film.move(to: .completed)
    let moved = KnowledgeData(neuroBits: [note, book, film], people: [], interactions: [])
    #expect(moved.shown(bit, in: .all) == film.id && moved.shown(nil, in: .all) == book.id)
}

@Test func aFilterShowsOnlyWhatItLists() {
    let film = NeuroBit(title: "Film", kind: .media(.completed, rating: 4)), first = NeuroBit(title: "A note", kind: .note)
    let second = NeuroBit(title: "Second note", kind: .note)
    let data = KnowledgeData(neuroBits: [first, film, second], people: [], interactions: [])
    #expect(data.neuroBits(in: .notes) == [first, second] && data.neuroBits(in: .media) == [film])
    #expect(data.shown(film.id, in: .notes) == first.id, "the first one, in place of one that is not listed")
    #expect(data.shown(second.id, in: .notes) == second.id, "one that is listed stays")
    #expect(data.shown(film.id, in: .documents) == nil && data.shown(film.id, in: .all) == film.id)
}

@Test func anInteractionIsAboutItsOwnTopicsAndNotItsPersons() {
    let pricing = RecordID<Topic>(), product = RecordID<Topic>()
    let people = ["Omar", "Priya"].map { Person(name: $0, topics: [product]) }
    func talk(_ who: Int, _ days: Int, _ note: String, _ topics: [RecordID<Topic>]) -> Interaction {
        Interaction(person: people[who].id, on: thursday.adding(-days), note: note, topics: topics)
    }
    let data = KnowledgeData(
        neuroBits: [], people: people,
        interactions: [talk(0, 9, "One price\nin large type", [pricing]), talk(1, 2, "Per project", [pricing]), talk(1, 1, "", [])])
    #expect(data.interactions(about: pricing).map(\.firstLine) == ["Per project", "One price"], "newest first")
    #expect(data.interactions(about: product).isEmpty)
}

@Test func aNeuroBitListsWhatPutsItToUse() {
    let note = RecordID<NeuroBit>()
    func using(
        _ title: String, _ priority: Priority = .p2, due: Day = thursday, done: Day? = nil, dropped: Day? = nil
    ) -> Action {
        Action(
            title: try! Title(title), doDate: due, priority: priority, completedOn: done, droppedOn: dropped, neuroBit: note)
    }
    let life = World().life([
        using("later"), using("first", .p1, due: thursday.adding(4)), using("dropped", dropped: thursday),
        using("a month ago", done: thursday.adding(-30)), using("done", done: thursday.adding(-29)),
        using("done today", done: thursday), action("other"),
    ])
    let uses = life.openAndDoneLately { $0.neuroBit == note }
    #expect(uses.open.map(\.title.text) == ["first", "later"])
    #expect(uses.done.map(\.title.text) == ["done today", "done"])
}

@Test func anActionKeepsItsNeuroBitWhenItMoves() {
    let note = RecordID<NeuroBit>(), other = RecordID<NeuroBit>()
    let task = Action(title: try! Title("Write the page"), doDate: thursday, priority: .p1, neuroBit: note)
    #expect(task.moved(to: thursday.adding(2), today: thursday).neuroBit == note)
    #expect(ActionChange.use(other).undone(for: task) == [.use(note)])
    #expect(ActionChange.use(nil).undone(for: task) == [.use(note)])
    #expect(ActionChange.use(note).undone(for: task) == [])
    #expect(!ActionChange.use(nil).canTakeStar(of: task, today: thursday))
}

// MARK: Small rules

@Test func weeksAreNamedAcrossMonths() {
    func week(_ monday: String) -> String { Day.week(Day(iso: monday)!, today: thursday) }
    #expect(week("2027-01-25") == "25–31 January")
    #expect(week("2027-03-29") == "29 March – 4 April")
    #expect(week("2026-12-28") == "28 December – 3 January")
    #expect(week("2026-07-13") == "13–19 July 2026")
    #expect(week("2026-09-28") == "28 Sep – 4 Oct 2026")
}

@Test func pillarsAreCheckedByPlace() {
    #expect(PillarsAndPurpose.problems(in: ["Health", " ", "health"]) == [1: "A Pillar is required", 2: "Already a Pillar"])
}

@Test func aTrackerNameIsTakenWhateverItsCase() {
    let sleep = Tracker(name: "Sleep", kind: .number(unit: "h", decimals: 1))
    #expect(Tracker.problem(withName: "sleep ", among: [sleep]) == "Another Tracker is named Sleep.")
    #expect(Tracker.problem(withName: "sleep", among: [sleep], except: sleep.id) == nil)
    #expect(sleep.detail == "h, 1 decimal place")
}

@Test func aGoalsBranchesAreByTargetWithCompletedOnesLast() {
    let world = World()
    func project(_ title: String, _ target: Day, _ status: Project.Status = .active) -> Project {
        Project(id: RecordID(), goal: world.run.id, title: title, target: target, status: status)
    }
    let routine = Routine(id: RecordID(), goal: world.run.id, title: "Jog", status: .active, createdOn: thursday)
    let dropped = Goal(id: RecordID(), aspiration: world.health.id, title: "Swim", target: thursday, status: .dropped, createdOn: Day(iso: "2026-12-14")!)
    let life = LifeData(
        today: thursday,
        alignment: Alignment(
            aspirations: [world.health, world.home], goals: [dropped, world.run, world.sleep],
            projects: [
                project("Let go", thursday.adding(-9), .dropped), project("Late", thursday.adding(20)),
                project("Finished", thursday.adding(-5), .completed),
                project("Early", thursday.adding(10)),
            ],
            routines: [routine]),
        actions: [])
    let plan = AspirationPlan(life, world.health)
    #expect(plan.goals.map(\.goal.title) == ["Sleep", "Run", "Swim"])
    #expect(plan.goals[1].children.map(\.title) == ["Early", "Late", "Finished", "Let go", "Jog"])
    #expect(AspirationPlan(life, world.home).goals.isEmpty)
}

@Test func plannedActionsStartTodayAndOpenOnesIncludeOverdue() {
    let world = World()
    let link = Action.Link.project(world.project.id)
    let life = world.life([
        action("Next week", on: thursday.adding(7), link), action("Overdue", on: thursday.adding(-2), link),
        action("Done", done: thursday, link), action("Low", .p3, link), action("High", .p1, link), action("Elsewhere"),
    ])
    #expect(life.planned(for: world.run).map(\.title.text) == ["High", "Low", "Next week"])
    #expect(life.work(in: world.project).ahead.map(\.title.text) == ["High", "Low", "Next week"])
    #expect(life.work(in: world.project).overdue.map(\.title.text) == ["Overdue"])
    #expect(life.planned(for: world.sleep).isEmpty)
}

@Test func averagesShowEveryDecimalPlace() {
    let sleep = Tracker(name: "Sleep", kind: .number(unit: "h", decimals: 2))
    #expect(sleep.padded("7") == "7.00")
    #expect(sleep.padded("7.5") == "7.50")
    #expect(sleep.padded("7.25") == "7.25")
    #expect(Tracker(name: "Steps", kind: .number(unit: "", decimals: 0)).padded("7") == "7")
}

@Test func aNumberFarAboveTheUsualOneLooksLikeASlip() {
    let sleep = Tracker(name: "Sleep", kind: .number(unit: "h", decimals: 1))
    func usual(_ value: TrackedValue?, _ earlier: String...) -> String? {
        sleep.usual(ratherThan: value, after: earlier.map(TrackedValue.number))
    }
    #expect(usual(.number("75"), "6.8", "6.2", "7.6") == "6.8 h")
    #expect(usual(.number("45"), "7", "7.5", "8") == "7.5 h")
    #expect(usual(.number("9.5"), "6.8", "6.2", "7.6") == nil)
    #expect(usual(nil, "6.8", "6.2", "7.6") == nil)
    // An earlier slip does not make the next one usual.
    #expect(usual(.number("75"), "74", "6.2", "7.6", "7") == "7.0 h")
    // Two days are too few to tell, and days with none do not count.
    #expect(usual(.number("75"), "6.8", "6.2") == nil)
    #expect(usual(.number("3"), "0", "0", "0", "0", "2.5") == nil)
    #expect(usual(.number("-40"), "-4.5", "-5", "-6") == "-5.0 h")
    let energy = Tracker(name: "Energy", kind: .scale)
    #expect(energy.usual(ratherThan: .scale(5), after: [.scale(1), .scale(1), .scale(1)]) == nil)
}

@Test func anEmptyTitleIsNoProblemYet() {
    #expect(Title.problem(with: "") == nil)
    #expect(Title.problem(with: "  ") == Title.Invalid.empty.reason)
    #expect(Title.problem(with: String(repeating: "a", count: 200)) == nil)
    #expect(Title.problem(with: String(repeating: "a", count: 201)) == Title.Invalid.tooLong.reason)
}

@Test func aDateHasItsYearOnlyWhenItCouldBeMisread() {
    #expect(Day(iso: "2027-12-01")!.short(today: thursday) == "1 Dec")
    #expect(Day(iso: "2026-12-01")!.short(today: thursday) == "1 Dec")
    #expect(Day(iso: "2026-01-28")!.short(today: thursday) == "28 Jan 2026")
    #expect(Day(iso: "2028-01-28")!.short(today: thursday) == "28 Jan 2028")
}

@Test(arguments: [
    ("15:30", "15:30", "3:30 pm"), ("9:05", "09:05", "9:05 am"), ("3:30 PM", "15:30", "3:30 pm"),
    ("3pm", "15:00", "3:00 pm"), ("12 am", "00:00", "12:00 am"), ("12:15 p.m.", "12:15", "12:15 pm"),
])
func timesAreReadAsPeopleWriteThem(written: String, text: String, halfDay: String) {
    let time = TimeOfDay(written: written)
    #expect(time?.text == text && time?.halfDayText == halfDay)
}
@Test(arguments: ["", "3", "24:00", "12:60", "13 pm", "0 am", "half three", "3:3"])
func otherWordsAreNotATime(written: String) { #expect(TimeOfDay(written: written) == nil) }

@Test func aTimeOrdersActionsOfOnePriorityAndDay() {
    func at(_ title: String, _ time: String?) -> Action {
        Action(
            title: try! Title(title), doDate: thursday, priority: .p2, time: time.flatMap { TimeOfDay(written: $0) })
    }
    let ordered = LifeData.inOrder([at("Any time", nil), at("Dentist", "15:30"), at("Standup", "9:30")])
    #expect(ordered.map(\.title.text) == ["Standup", "Dentist", "Any time"])
}

private func dropped(_ title: String, due: Day = thursday, on day: Day = thursday, _ link: Action.Link = .none) -> Action {
    Action(title: try! Title(title), doDate: due, priority: .p2, droppedOn: day, link: link)
}

@Test func aDroppedActionIsNothingToDoAndServesNothing() {
    let w = World()
    let late = dropped("late", due: thursday.adding(-2), .project(w.project.id))
    let ahead = dropped("ahead", due: thursday.adding(1), .project(w.project.id))
    let life = w.life([late, ahead, dropped("today")])
    #expect(life.overdue.isEmpty)
    #expect(life.open(on: thursday).isEmpty)
    #expect(life.open(on: thursday.adding(1)).isEmpty)
    #expect(life.work(in: w.project).isEmpty)
    #expect(life.planned(for: w.run).isEmpty)
    #expect(life.gaps.contains(.stalledProject(w.project)))
    #expect(life.done(on: thursday).isEmpty)
}

@Test func todayListsWhatWasDroppedLastAndCountsItNowhere() {
    let w = World()
    let gone = dropped("gone", due: thursday.adding(-2), .project(w.project.id))
    let plan = w.plan([gone, action("a")])
    #expect(plan.sections.map(\.kind) == [.today, .dropped])
    #expect(plan.sections[1].actions == [gone])
    #expect(plan.counted.map(\.title.text) == ["a"])
    #expect(plan.cards.first { $0.goal == w.run }?.isDry == true)
}

@Test func aDayThatPassedKeepsWhatWasDroppedAfterIt() {
    let w = World()
    let day = thursday.adding(-2)
    let starred = dropped("starred", due: day), plain = dropped("plain", due: day), sameDay = dropped("same day", due: day, on: day)
    let plan = w.plan(day: day, [starred, plain, sameDay], starred: [starred])
    #expect(plan.sections.map(\.kind) == [.success(.past), .notDone, .dropped])
    #expect(plan.sections[0].count == "0 of 1 done")
    #expect(plan.sections.map(\.actions) == [[starred], [plain], [sameDay]])
    let missed = week(w.life([starred, plain, sameDay])).rows.last?.cells[1].missed
    #expect(Set(missed?.map(\.title.text) ?? []) == ["starred", "plain"])
}

@Test func theNextActionIsSelectedWhenOneIsDropped() {
    let w = World()
    let a = action("a", .p1), b = action("b", .p2), c = action("c", .p3)
    func gone(_ action: Action) -> Action {
        Action(id: action.id, title: action.title, doDate: thursday, priority: action.priority, droppedOn: thursday)
    }
    let before = w.plan([a, b, c])
    #expect(w.plan([a, gone(b), c]).selection(b.id, before: before) == c.id)
    #expect(w.plan([a, b, gone(c)]).selection(c.id, before: before) == b.id)
    #expect(w.plan([gone(a)]).selection(a.id, before: w.plan([a])) == nil)
    let after = w.plan([a, gone(b), c])
    #expect(after.selection(b.id, before: after) == b.id, "a dropped one can be selected")
    #expect(before.selection(b.id, before: after) == b.id, "and stays selected when it is restored")
}

@Test func aDroppedActionCannotBeStarred() {
    var entry = DailyEntry(date: thursday)
    #expect(throws: DailyEntry.Refused.notOnThisDay) { try entry.toggleStar(dropped("gone")) }
}

@Test func aRoutineDroppedTodayCanBeAddedAgainAndHidesOlderMissedDays() {
    let w = World()
    let routine = spanish(w, [1, 2, 3, 4, 5, 6, 7])
    let missed = action("missed", on: thursday.adding(-1), Action.Link.routine(routine.id))
    let life = routineLife(w, routine, [missed, dropped("today", .routine(routine.id))])
    #expect(life.todaysAction(of: routine) == nil)
    #expect(life.overdue.isEmpty)
    let ahead = thursday.adding(2)
    let planned = routineLife(w, routine, [dropped("ahead", due: ahead, .routine(routine.id))]).planned(of: routine)
    #expect(planned.filter { $0.doDate == ahead }.map(\.isExpected) == [true])
}

@Test func aDropSaysWhatItTookOffTheLists() {
    let w = World(), routine = spanish(w, [1, 2, 3, 4, 5, 6, 7])
    let link = Action.Link.routine(routine.id)
    let missed = dropped("missed", due: thursday.adding(-1), link), now = dropped("now", link)
    let life = routineLife(w, routine, [missed, now, dropped("by hand")])
    #expect(life.dropped(on: thursday).map(\.title.text) == ["now", "by hand"])

    let run = Dropped.Before<Goal, Goal.Status>(w.run.id, .active), plan = Dropped.Before<Project, Project.Status>(w.project.id, .active)
    func says(_ goal: Dropped.Before<Goal, Goal.Status>?, projects: Int, _ actions: [Action]) -> String {
        life.summary(
            of: Dropped(goal: goal, projects: Array(repeating: plan, count: projects), actions: actions.map { .init($0.id) }))
    }
    #expect(says(run, projects: 0, []) == "Dropped")
    #expect(says(run, projects: 1, []) == "Dropped, with 1 Project")
    #expect(says(run, projects: 2, [missed, now]) == "Dropped, with 2 Projects and 1 Action")
    #expect(says(nil, projects: 1, [now, action("x")]) == "Dropped, with 2 Actions", "a Project does not count itself")
}

@Test func everyChangeToAnActionCanBeTakenBack() throws {
    let project = RecordID<Project>(), topic = RecordID<Topic>(), noon = TimeOfDay(written: "12:00")
    let open = Action(title: try Title("a"), doDate: thursday, priority: .p2, link: .project(project), time: noon)
    let done = action("b", done: thursday), gone = dropped("c"), wednesday = thursday.adding(-1)
    let friday = thursday.adding(1), priya = RecordID<Person>()
    let cases: [(ActionChange, Action, [ActionChange])] = [
        (.complete(on: thursday), open, [.reopen]), (.complete(on: friday), gone, [.reopen, .drop(on: thursday)]),
        (.complete(on: friday), done, []), (.complete(on: wednesday), done, [.reopen, .complete(on: thursday)]),
        (.drop(on: thursday), open, [.reopen]), (.drop(on: friday), gone, []),
        (.reopen, done, [.complete(on: thursday)]), (.reopen, gone, [.drop(on: thursday)]), (.reopen, open, []),
        (.move(to: friday), open, [.move(to: thursday)]), (.move(to: thursday), open, []),
        (.rename(try Title("z")), open, [.rename(open.title)]), (.rename(open.title), open, []),
        (.prioritize(.p1), open, [.prioritize(.p2)]), (.prioritize(.p2), open, []),
        (.setTime(nil), open, [.setTime(noon)]), (.setTime(nil), done, []),
        (.link(nil), open, [.link(project)]), (.link(project), done, [.link(nil)]), (.link(nil), done, []),
        (.toggle(topic), open, [.toggle(topic)]),
        (.setPerson(priya), done, [.setPerson(nil)]), (.setPerson(nil), open, []),
        (.setDeadline(friday), done, [.setDeadline(nil)]), (.setDeadline(nil), open, []),
        (.wait(since: wednesday), open, [.wait(since: nil)]), (.wait(since: nil), open, []),
    ]
    for (change, action, back) in cases { #expect(change.undone(for: action) == back, "\(change)") }
    let move = ActionChange.move(to: friday)
    #expect(move.canTakeStar(of: open, today: thursday) && !move.canTakeStar(of: open, today: friday))
    #expect(!ActionChange.complete(on: thursday).canTakeStar(of: open, today: thursday))
    #expect([topic].toggling(topic).isEmpty)
    #expect([].toggling(topic) == [topic])
}

@Test func aStarComesBackToItsPlace() {
    let a = action("a"), b = action("b"), c = action("c"), d = action("d")
    func entry(_ actions: Action...) -> DailyEntry { DailyEntry(date: thursday, success: actions.map(\.id)) }
    func restored(_ entry: DailyEntry, _ action: Action, from earlier: DailyEntry) -> [RecordID<Action>] {
        var entry = entry
        entry.restoreStar(of: action.id, from: earlier)
        return entry.success
    }
    #expect(restored(entry(b, c), a, from: entry(a, b, c)) == [a.id, b.id, c.id])
    #expect(restored(entry(), c, from: entry(a, b, c)) == [c.id])
    #expect(restored(entry(b, c, d), a, from: entry(a, b, c)) == [b.id, c.id, d.id], "no room for a fourth")
    #expect(restored(entry(a, b), b, from: entry(a)) == [a.id], "it had none")
}
