import LifeOSDomain
import Testing

@testable import LifeOSUI

private let thursday = Day(iso: "2027-01-28")!
private let sleep = Tracker(name: "Sleep", kind: .number(unit: "h", decimals: 1), version: 1)

@MainActor private func open(_ server: FakeServer) async -> AppStore {
    let store = AppStore(repository: server) { thursday }
    await store.load()
    return store
}
/// Types a night, and leaves the field.
@MainActor private func sleep(_ hours: String, in store: AppStore) async {
    store.typeNumber(hours, for: sleep)
    await store.saveText(on: [.day(store.day)]).value
}

// MARK: Where something went

@MainActor @Test func whatIsDoneAheadOfItsDayIsInTheListOfToday() async throws {
    let ahead = Action(title: try Title("Write to Priya"), doDate: thursday.adding(1), priority: .p2)
    let late = Action(title: try Title("Renew car insurance"), doDate: thursday.adding(-2), priority: .p2)
    let server = FakeServer(today: thursday, actions: [ahead, late]), store = await open(server)
    store.open(thursday.adding(1))
    await store.load()
    await store.toggleDone(ahead)
    #expect(await server.actions.first?.completedOn == thursday)
    #expect(store.notice?.text == "Done today. It is in today’s list.")
    #expect(store.notice?.canUndo == true)
    store.open(thursday)
    await store.load()
    #expect(store.plan?.sections.first { $0.kind == .completed }?.actions.map(\.id) == [ahead.id])
    await store.apply(.complete(on: thursday.adding(-2)), to: late.id)
    #expect(store.notice?.text == "Done on Tue 26 Jan")
}

// MARK: Tracker values

@MainActor @Test func undoBringsBackTheTrackerValueBefore() async throws {
    let server = FakeServer(today: thursday, trackers: [sleep]), store = await open(server)
    await sleep("7.4", in: store)
    await sleep("74", in: store)
    #expect(await server.values[thursday]?[sleep.id] == .number("74"))
    await store.undo()
    #expect(await server.values[thursday]?[sleep.id] == .number("7.4"))
    #expect(store.numberText(for: sleep) == "7.4")
    #expect(store.notice?.text == "Sleep is 7.4 h again")
    await store.undo()
    #expect(await server.values[thursday]?[sleep.id] == nil)
    #expect(store.notice?.text == "Sleep has no value again")
    #expect(!store.canUndo)
}

/// Else both would take the first value for the one before.
@MainActor @Test func twoValuesEnteredQuicklyAreTakenBackOneByOne() async throws {
    let energy = Tracker(name: "Energy", kind: .scale, version: 1)
    let server = FakeServer(today: thursday, trackers: [energy]), store = await open(server)
    await store.record(.scale(2), for: energy)
    await server.hold(.record)
    let three = Task { await store.record(.scale(3), for: energy) }
    while await server.waiting(.record) == 0 { await Task.yield() }
    let four = Task { await store.record(.scale(4), for: energy) }
    try await Task.sleep(for: .milliseconds(30))
    await server.release(.record)
    await three.value
    await four.value
    await store.undo()
    #expect(await server.values[thursday]?[energy.id] == .scale(3))
    await store.undo()
    #expect(await server.values[thursday]?[energy.id] == .scale(2))
}

@MainActor @Test func undoGoesToTheDayOfTheValue() async throws {
    let server = FakeServer(today: thursday, trackers: [sleep]), store = await open(server)
    store.open(thursday.adding(-1))
    await store.load()
    await sleep("6.5", in: store)
    store.open(thursday)
    await store.load()
    await store.undo()
    #expect(await server.values[thursday.adding(-1)]?[sleep.id] == nil)
    #expect(store.notice?.text == "Sleep on Wed 27 Jan has no value again")
}

@MainActor @Test func theEndOfDayPanelTakesBackValuesAndNoActionBehindIt() async throws {
    let action = Action(title: try Title("Call Mum"), doDate: thursday, priority: .p2)
    let server = FakeServer(today: thursday, actions: [action], trackers: [sleep]), store = await open(server)
    await store.apply(.rename(try Title("Call Dad")), to: action.id)
    store.isEndOfDayOpen = true
    await store.record(.number("7.4"), for: sleep)
    #expect(store.canUndo)
    await store.undo()
    #expect(await server.values[thursday]?[sleep.id] == nil)
    #expect(!store.canUndo)
    await store.undo()
    store.isEndOfDayOpen = false
    await store.saveText(on: []).value
    #expect(await server.actions.first?.title.text == "Call Dad")
    await store.undo()
    #expect(await server.actions.first?.title.text == "Call Mum")
}

@MainActor @Test func aValueThatCouldNotBeTakenBackCanBeLater() async throws {
    let server = FakeServer(today: thursday, trackers: [sleep]), store = await open(server)
    await sleep("7.4", in: store)
    await server.set(isAway: true)
    await store.undo()
    #expect(store.failure != nil)
    await server.set(isAway: false)
    await store.undo()
    #expect(await server.values[thursday]?[sleep.id] == nil)
}

// MARK: Drops

private let health = LifeAspiration(id: RecordID(), title: "Health that lasts", isActive: true)
private let swim = Goal(
    id: RecordID(), aspiration: health.id, title: "Swim 1 km without stopping", target: Day(iso: "2027-09-30")!,
    status: .notStarted, createdOn: Day(iso: "2026-12-14")!)
private let pool = Project(
    id: RecordID(), goal: swim.id, title: "Find a pool", target: Day(iso: "2027-03-31")!, status: .planned)
private let stretch = Routine(
    id: RecordID(), goal: swim.id, title: "Stretch", status: .paused, createdOn: Day(iso: "2026-12-14")!)
private func alignment() -> Alignment {
    Alignment(aspirations: [health], goals: [swim], projects: [pool], routines: [stretch])
}

@MainActor @Test func aDroppedGoalComesBackAsItWas() async throws {
    let server = FakeServer(today: thursday, alignment: alignment()), store = await open(server)
    store.go(.aspiration(health.id))
    await store.load()
    await store.drop(swim)
    #expect(await server.alignment.goals.first?.status == .dropped)
    #expect(await server.alignment.projects.first?.status == .dropped)
    #expect(store.notice?.text == "Dropped, with 1 Project")
    #expect(store.notice?.canUndo == true)
    await store.undo()
    #expect(await server.alignment.goals.first?.status == .notStarted)
    #expect(await server.alignment.projects.first?.status == .planned)
    #expect(store.node == .goal(swim.id))
    #expect(!store.canUndo)
}

@MainActor @Test func aLifeAspirationIsPutAwayAndTakenUpAgain() async throws {
    let server = FakeServer(today: thursday, alignment: alignment()), store = await open(server)
    func stored() async -> LifeAspiration { await server.alignment.aspiration(health.id)! }
    store.go(.aspiration(health.id))
    await store.load()
    await store.changeActivity(of: health)
    #expect(await !stored().isActive)
    #expect(store.notice?.text == "“Health that lasts” is inactive" && store.notice?.canUndo == true)
    await store.changeActivity(of: stored())
    #expect(await stored().isActive && store.notice?.text == "“Health that lasts” is active again")
    await store.undo()
    #expect(await !stored().isActive)
    store.go(.day(thursday))
    await store.load()
    await store.undo()
    #expect(await stored() == health)
    #expect(!store.canUndo)
}

/// Each has the list of what to fix, which can put one away.
@MainActor @Test func aLifeAspirationComesBackWhereverItCanBePutAway() async throws {
    for place in [AppStore.Place.overview, .aspiration(health.id), .duoCycle, .week(thursday.monday)] {
        let server = FakeServer(today: thursday, alignment: alignment()), store = await open(server)
        store.go(place)
        await store.load()
        await store.changeActivity(of: health)
        #expect(await server.alignment.aspiration(health.id)?.isActive == false)
        #expect(store.notice?.canUndo == true && store.canUndo, "in \(place)")
        await store.undo()
        #expect(await server.alignment.aspiration(health.id) == health, "in \(place)")
        #expect(store.notice?.text == "Undone")
    }
}

@MainActor @Test func aRemovedDuoCycleComesBackWithItsPriorities() async throws {
    let cycle = DuoCycle(
        start: Day(iso: "2027-03-01")!, priorities: [.init(title: "Swim", goal: swim.id), .init(title: "Host Mum")], version: 4)
    for place in [AppStore.Place.duoCycle, .year(2027)] {
        let server = FakeServer(today: thursday, alignment: alignment(), cycle: cycle), store = await open(server)
        store.go(place)
        await store.load()
        #expect(await store.remove(cycle) == nil)
        #expect(await server.cycle == nil)
        #expect(store.notice?.text == "Removed the DuoCycle from 1 Mar" && store.notice?.canUndo == true)
        await store.undo()
        let back = await server.cycle
        #expect((back?.id, back?.start) == (cycle.id, cycle.start) && back?.priorities == cycle.priorities)
        #expect(!store.canUndo)
    }
}

@MainActor @Test func aRemovedDuoCycleSaysWhyItCannotComeBack() async throws {
    let start = Day(iso: "2027-03-01")!, cycle = DuoCycle(start: start, priorities: [.init(title: "Swim")])
    let server = FakeServer(today: thursday, alignment: alignment(), cycle: cycle), store = await open(server)
    store.go(.duoCycle)
    await store.load()
    #expect(await store.remove(cycle) == nil)
    // From another client.
    try await server.create(DuoCycle(start: start, priorities: [.init(title: "Rest")]))
    await store.undo()
    #expect(store.notice?.text == "The fake server cannot do this" && store.notice?.canUndo == false)
}

@MainActor @Test func aDropCanBeTakenBackInDayAndNoLongerAnywhereElse() async throws {
    for (place, comesBack) in [(AppStore.Place.day(thursday), true), (.overview, false)] {
        let server = FakeServer(today: thursday, alignment: alignment()), store = await open(server)
        store.go(.aspiration(health.id))
        await store.load()
        await store.drop(swim)
        store.go(place)
        await store.load()
        await store.saveText(on: []).value
        #expect(store.canUndo == comesBack)
        await store.undo()
        #expect(await server.alignment.goals.first?.status == (comesBack ? .notStarted : .dropped))
    }
}

@MainActor @Test func anotherChangeEndsTheUndoOfADrop() async throws {
    let server = FakeServer(today: thursday, alignment: alignment()), store = await open(server)
    store.go(.aspiration(health.id))
    await store.load()
    await store.drop(swim)
    await store.change { (repository, _) async throws(ServerRefusal) in try await repository.set(.active, of: swim.id) }
    #expect(!store.canUndo)
    await store.undo()
    #expect(await server.alignment.goals.first?.status == .active)
}

@MainActor @Test func aDroppedProjectSaysWhatWentAlongAndAllOfItComesBack() async throws {
    func action(_ title: String) throws -> Action {
        Action(title: try Title(title), doDate: thursday, priority: .p2, link: .project(pool.id))
    }
    for count in 0...2 {
        let actions = try ["Ask about lanes", "Buy goggles"].prefix(count).map(action)
        let server = FakeServer(today: thursday, alignment: alignment(), actions: actions), store = await open(server)
        store.go(.aspiration(health.id))
        await store.load()
        await store.drop(pool)
        #expect(await server.alignment.projects.first?.status == .dropped)
        #expect(await server.actions.filter(\.isDropped).count == count)
        #expect(store.notice?.text == ["Dropped", "Dropped, with 1 Action", "Dropped, with 2 Actions"][count])
        await store.undo()
        #expect(await server.alignment.projects.first?.status == .planned)
        #expect(await server.actions.filter(\.isOpen).count == count)
        #expect(store.node == .project(pool.id))
    }
}

@MainActor @Test func aDroppedRoutineComesBackAsItWasWithItsActions() async throws {
    let action = Action(title: try Title("Stretch"), doDate: thursday, priority: .p2, link: .routine(stretch.id))
    let server = FakeServer(today: thursday, alignment: alignment(), actions: [action]), store = await open(server)
    store.go(.aspiration(health.id))
    await store.load()
    await store.drop(stretch)
    #expect(await server.alignment.routines.first?.status == .dropped)
    #expect(await server.actions.first?.isDropped == true)
    #expect(store.notice?.text == "Dropped, with 1 Action")
    await store.undo()
    #expect(await server.alignment.routines.first?.status == .paused)
    #expect(await server.actions.first?.isOpen == true)
    #expect(store.node == .routine(stretch.id))
}

@MainActor @Test func aRoutineWithoutAGoalIsDroppedAndComesBackInOverview() async throws {
    let bins = Routine(id: RecordID(), goal: nil, title: "Take the bins out", status: .active, createdOn: thursday)
    let action = Action(title: try Title(bins.title), doDate: thursday, priority: .p2, link: .routine(bins.id))
    let alignment = Alignment(aspirations: [], goals: [], projects: [], routines: [bins])
    let server = FakeServer(today: thursday, alignment: alignment, actions: [action]), store = await open(server)
    store.go(.overview)
    await store.load()
    await store.change(bins, by: bins.changes.last!)
    #expect(await server.alignment.routines.first?.status == .dropped)
    #expect(store.notice?.text == "Dropped, with 1 Action")
    await store.undo()
    #expect(await server.alignment.routines == [bins])
    #expect(await server.actions.first?.isOpen == true)
    #expect(store.notice?.text == "Undone")
}

@MainActor @Test func aTitleThatRepeatsStaysInNewActionUntilItsRoutineIsThere() async throws {
    let store = await open(FakeServer(today: thursday, alignment: alignment())), typed = "Water the plants every sunday"
    store.draftTitle = typed
    let written = try #require(store.writtenAction.routine)

    store.makeRoutine(written)
    // Nothing would be lost, so nothing asks.
    #expect(store.closeTopmost())
    #expect(store.dialog == nil && store.draftTitle == typed)

    store.makeRoutine(written)
    store.formChanged(store.dialogNumber, isTyped: true)
    #expect(store.closeTopmost())
    #expect(store.isAskingToDiscard && store.dialog != nil)

    guard case .routine(nil, nil, "Water the plants", let days, let created?) = store.dialog else {
        Issue.record("New Routine did not open filled in, without a Goal")
        return
    }
    #expect(days == .weekly(Weekdays(iso: [7])))
    created(Routine(id: RecordID(), goal: nil, title: "Water the plants", status: .active, days: days, createdOn: thursday))
    #expect(store.draftTitle.isEmpty && store.notice?.text == "Routine added, Sun")
}

@MainActor @Test func undoWaitsForADropThatStillSaves() async throws {
    let server = FakeServer(today: thursday, alignment: alignment()), store = await open(server)
    store.go(.aspiration(health.id))
    await store.load()
    await server.hold(.dropProject)
    let drop = Task { await store.drop(pool) }
    while await server.waiting(.dropProject) == 0 { await Task.yield() }
    #expect(store.canUndo)
    let undo = Task { await store.undo() }
    try await Task.sleep(for: .milliseconds(30))
    await server.release(.dropProject)
    await drop.value
    await undo.value
    #expect(await server.alignment.projects.first?.status == .planned)
}

/// The star that comes back changes the day, which has text that is not saved yet.
@MainActor @Test func whatIsTypedInDayOutlivesADropTakenBackThere() async throws {
    let lanes = Action(title: try Title("Ask about lanes"), doDate: thursday, priority: .p2, link: .project(pool.id))
    let entry = DailyEntry(date: thursday, success: [lanes.id], reflection: "", version: 3)
    let server = FakeServer(today: thursday, alignment: alignment(), actions: [lanes], entries: [entry])
    let store = await open(server)
    store.go(.aspiration(health.id))
    await store.load()
    await store.drop(pool)
    #expect(await server.entries[thursday]?.success == [])
    store.go(.day(thursday))
    await store.load()
    store.reflection = "A good day"
    await store.undo()
    await store.saveText(on: [.day(thursday)]).value
    #expect(store.conflict == nil)
    #expect(await server.entries[thursday]?.reflection == "A good day")
    #expect(await server.entries[thursday]?.success == [lanes.id])
}
