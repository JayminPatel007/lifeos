import LifeOSDomain
import Testing

@testable import LifeOSUI

private let thursday = Day(iso: "2027-01-28")!

/// A store on `place`, with everything there loaded.
@MainActor private func open(_ place: AppStore.Place, on server: FakeServer) async throws -> AppStore {
    let store = AppStore(repository: server) { thursday }
    store.go(place)
    try await eventually { store.life != nil }
    return store
}

/// Waits for what happens in a task of its own.
@MainActor private func eventually(_ isTrue: () async -> Bool) async throws {
    for _ in 0..<2_000 {
        if await isTrue() { return }
        try await Task.sleep(for: .milliseconds(1))
    }
    Issue.record("it never happened")
}

/// Begins `second` while the server still works on the save of `first`.
@MainActor private func quickly(
    _ request: FakeServer.Request, on server: FakeServer, first: @escaping @MainActor () async -> Void,
    second: @escaping @MainActor () async -> Void
) async throws {
    await server.hold(request)
    let one = Task { await first() }
    try await eventually { await server.waiting(request) == 1 }
    let two = Task { await second() }
    // Long enough to get to the server, if it does not wait.
    try await Task.sleep(for: .milliseconds(30))
    await server.release(request)
    await one.value
    await two.value
}

private func cycle(_ titles: [String]) -> DuoCycle {
    DuoCycle(start: Day(iso: "2027-01-04")!, priorities: titles.map { .init(title: $0) }, version: 1)
}

@MainActor @Test func twoPrioritiesCheckedQuicklyAreBothAchieved() async throws {
    let cycle = cycle(["Run", "Save"]), server = FakeServer(today: thursday, cycle: cycle)
    let store = try await open(.duoCycle, on: server)
    try await quickly(.saveCycle, on: server) { await store.toggleAchieved(0, in: cycle.id) } second: {
        await store.toggleAchieved(1, in: cycle.id)
    }
    #expect(await server.cycle?.priorities.map(\.isAchieved) == [true, true])
    #expect(store.conflict == nil)
}

@MainActor @Test func aQuickChangeWaitsForTheScreenThatWasOpenedMeanwhile() async throws {
    let cycle = cycle(["Run", "Save"]), server = FakeServer(today: thursday, cycle: cycle)
    let store = try await open(.duoCycle, on: server)
    await server.hold(.life)
    let one = Task { await store.toggleAchieved(0, in: cycle.id) }
    try await eventually { await server.waiting(.life) == 1 }
    let two = Task { await store.toggleAchieved(1, in: cycle.id) }
    await server.hold(.life)
    store.go(.trackers)
    try await eventually { await server.waiting(.life) == 2 }
    // The load after the first change ends first, and gives way to the one of the new screen.
    await server.release(.life)
    try await Task.sleep(for: .milliseconds(30))
    await server.release(.life)
    await one.value
    await two.value
    #expect(await server.cycle?.priorities.map(\.isAchieved) == [true, true])
    #expect(store.conflict == nil)
}

@MainActor @Test func aTrackerMovedTwiceQuicklyGoesTwoPlaces() async throws {
    let trackers = ["Sleep", "Energy", "Ran"].enumerated().map { Tracker(name: $1, kind: .scale, position: $0, version: 1) }
    let server = FakeServer(today: thursday, trackers: trackers)
    let store = try await open(.trackers, on: server)
    let down: @MainActor @Sendable () async -> Void = { _ = await store.moveTracker(trackers[0].id, by: 1) }
    try await quickly(.saveTracker, on: server, first: down, second: down)
    #expect(await server.trackers.map(\.name) == ["Energy", "Ran", "Sleep"])
    #expect(store.conflict == nil)
    await down()
    #expect(await server.trackers.map(\.name) == ["Energy", "Ran", "Sleep"])
    #expect(store.failure == nil)
}

/// Moving one shifts the others, which changes their version too.
@MainActor @Test func aTrackerRenamedWhileAnotherMovesKeepsItsName() async throws {
    let trackers = ["Sleep", "Energy"].enumerated().map { Tracker(name: $1, kind: .scale, position: $0, version: 1) }
    let server = FakeServer(today: thursday, trackers: trackers)
    let store = try await open(.trackers, on: server)
    try await quickly(.life, on: server) { await store.moveTracker(trackers[0].id, by: 1) } second: {
        await store.changeTracker(trackers[1].id) { tracker, _ in tracker.with(name: "Mood") }
    }
    #expect(await server.trackers.map(\.name) == ["Mood", "Sleep"])
    #expect(store.conflict == nil)
}

@MainActor @Test func aNeuroBitRatedTwiceQuicklyKeepsTheLastRating() async throws {
    let bit = NeuroBit(title: "The Mom Test", kind: .media(.completed, rating: nil), version: 1)
    let server = FakeServer(today: thursday, bits: [bit])
    let store = try await open(.neuroBits, on: server)
    try await quickly(.saveBit, on: server) { await store.changeNeuroBit(bit.id) { $0.rate(3) } } second: {
        // Day does not load NeuroBits again.
        store.go(.day(thursday))
        await store.changeNeuroBit(bit.id) { $0.rate(4) }
    }
    #expect(await server.bits.first?.rating == 4)
    #expect(store.conflict == nil)
}
