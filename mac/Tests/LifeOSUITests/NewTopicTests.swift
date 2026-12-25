import LifeOSDomain
import Testing

@testable import LifeOSUI

private let thursday = Day(iso: "2027-01-28")!

@MainActor private func openForm() async -> (store: AppStore, server: FakeServer, cooking: Topic) {
    let cooking = Topic(title: "Cooking")
    let server = FakeServer(today: thursday, topics: [cooking])
    let store = AppStore(repository: server) { thursday }
    await store.load()
    store.dialog = .topic(editing: nil, title: "")
    return (store, server, cooking)
}

@MainActor private func eventually(_ isTrue: () async -> Bool) async throws {
    for _ in 0..<2_000 {
        if await isTrue() { return }
        try await Task.sleep(for: .milliseconds(1))
    }
    Issue.record("it never happened")
}

@MainActor @Test func aNewTopicIsMadeAndChosen() async {
    let (store, server, _) = await openForm()
    var chosen: [RecordID<Topic>] = []
    store.newTopic = .init(picker: "form", title: " Spanish ")
    #expect(store.isNamingTopic)
    await store.addTopic { chosen.append($0) }
    let made = await server.topics.last
    #expect(made?.title == "Spanish")
    #expect(chosen == [made?.id])
    #expect(store.newTopic == nil)
    #expect(store.dialog != nil)
}

@MainActor @Test func theTitleOfATopicThatIsThereChoosesIt() async {
    let (store, server, cooking) = await openForm()
    var chosen: [RecordID<Topic>] = []
    store.newTopic = .init(picker: "form", title: "cooking")
    await store.addTopic { chosen.append($0) }
    #expect(chosen == [cooking.id])
    #expect(await server.topics == [cooking])
}

@MainActor @Test func aTopicThatCannotBeSavedKeepsItsTitle() async {
    let (store, server, _) = await openForm()
    var chosen: [RecordID<Topic>] = []
    store.newTopic = .init(picker: "form", title: "Spanish")
    await server.set(isAway: true)
    await store.addTopic { chosen.append($0) }
    #expect(store.isRefused(.newTopic))
    #expect(store.newTopic?.title == "Spanish")
    #expect(chosen.isEmpty)
    await server.set(isAway: false)
    await store.addTopic { chosen.append($0) }
    #expect(chosen.count == 1)
    #expect(!store.isRefused(.newTopic))
}

@MainActor @Test func escapeLeavesTheNewTopicBeforeTheForm() async throws {
    let (store, server, _) = await openForm()
    var chosen: [RecordID<Topic>] = []
    store.newTopic = .init(picker: "form", title: "Spanish")
    #expect(!store.mayLeaveForm() && store.isAskingToDiscard)
    #expect(store.closeTopmost())
    #expect(!store.isAskingToDiscard && store.newTopic?.title == "Spanish", "to go on with the form")
    await server.hold(.createTopic)
    let adding = Task { await store.addTopic { chosen.append($0) } }
    try await eventually { await server.waiting(.createTopic) == 1 }
    #expect(store.closeTopmost())
    #expect(store.newTopic == nil && store.dialog != nil)
    await server.release(.createTopic)
    await adding.value
    #expect(chosen.isEmpty, "it was left before it was made")
}
