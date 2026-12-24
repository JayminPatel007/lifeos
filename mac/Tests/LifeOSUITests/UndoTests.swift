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
