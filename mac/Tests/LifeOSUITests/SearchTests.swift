import LifeOSDomain
import Testing

@testable import LifeOSUI

private let thursday = Day(iso: "2027-01-28")!

@MainActor private func openSearch() async throws -> (store: AppStore, server: FakeServer, dentist: Action) {
    let dentist = Action(title: try Title("Dentist"), doDate: thursday.adding(5), priority: .p2, time: nil)
    let server = FakeServer(today: thursday, actions: [dentist, Action(title: try Title("Denim shirt"), doDate: thursday, priority: .p2)])
    let store = AppStore(repository: server) { thursday }
    await store.load()
    store.startSearch()
    return (store, server, dentist)
}

@MainActor private func eventually(_ isTrue: () async -> Bool) async throws {
    for _ in 0..<2_000 {
        if await isTrue() { return }
        try await Task.sleep(for: .milliseconds(1))
    }
    Issue.record("it never happened")
}

@MainActor @Test func aSlowAnswerToWhatWasTypedBeforeIsNotShown() async throws {
    let (store, server, _) = try await openSearch()
    await server.hold(.search)
    store.search = "Den"
    try await eventually { await server.waiting(.search) == 1 }
    store.search = "Dentist"
    try await eventually { store.found?.hits.map(\.title) == ["Dentist"] }
    await server.release(.search)
    try await Task.sleep(for: .milliseconds(20))
    #expect(store.found?.total == 1)
    store.search = " "
    #expect(store.found == nil)
}

@MainActor @Test func returnOpensAnActionOnItsDayOnceItIsFound() async throws {
    let (store, server, dentist) = try await openSearch()
    await server.hold(.search)
    store.search = "Dentist"
    let returned = Task { await store.openFirstFound() }
    try await eventually { await server.waiting(.search) == 1 }
    #expect(store.place.zone == .knowledge)
    await server.release(.search)
    await returned.value
    #expect(store.place == .day(thursday.adding(5)))
    #expect(store.selection == dentist.id)
    #expect(store.search.isEmpty)
    try await eventually { store.plan?.actions.map(\.id) == [dentist.id] }
    #expect(store.selection == dentist.id)
}

@MainActor @Test func aFoundReflectionOrReviewOpensWhereItWasWritten() async throws {
    let (store, _, _) = try await openSearch()
    store.open(.init(item: .reflection(thursday.adding(-11)), title: ""))
    #expect(store.place == .day(thursday.adding(-11)) && store.isEndOfDayOpen)
    store.startSearch()
    #expect(!store.isEndOfDayOpen)
    let monday = Day(iso: "2027-01-11")!
    store.open(.init(item: .weeklyReview(monday), title: ""))
    #expect(store.place == .week(monday) && store.isReviewOpen)
    store.startSearch()
    store.open(.init(item: .annualReview(2026), title: ""))
    #expect(store.place == .annualReview(2026) && !store.isReviewOpen)
}

@MainActor @Test func aFoundGoalOrProjectIsSelectedOnThePageOfItsLifeAspiration() async throws {
    let (store, _, _) = try await openSearch()
    let aspiration = RecordID<LifeAspiration>(), goal = RecordID<Goal>(), project = RecordID<Project>()
    store.search = "Street party"
    store.open(.init(item: .goal(goal, of: aspiration, .active), title: "Street party"))
    #expect(store.place == .aspiration(aspiration) && store.node == .goal(goal))
    #expect(store.search.isEmpty)
    store.startSearch()
    store.open(.init(item: .project(project, of: aspiration, .dropped), title: "Street party"))
    #expect(store.place == .aspiration(aspiration) && store.node == .project(project))
    store.startSearch()
    store.open(.init(item: .lifeAspiration(aspiration, isActive: false), title: "Street party"))
    #expect(store.place == .aspiration(aspiration) && store.node == nil)
}

@MainActor @Test func aSearchThatFailsSaysSoAndOpensNothing() async throws {
    let (store, server, _) = try await openSearch()
    store.search = "Den"
    try await eventually { store.found?.total == 2 }
    await server.set(isAway: true)
    store.search = "Dent"
    try await eventually { store.searchFailure == "The fake server is away" }
    await store.openFirstFound()
    #expect(store.place.zone == .knowledge)
    await server.set(isAway: false)
    store.search = "Dentist"
    try await eventually { store.searchFailure == nil && store.found?.total == 1 }
}
