import CoreGraphics
import LifeOSDomain
import Testing

@testable import LifeOSUI

private let thursday = Day(iso: "2027-01-28")!

/// A store on today, with the menu of its one Action open.
@MainActor private func openMenu() async throws -> (store: AppStore, server: FakeServer, action: Action) {
    let action = Action(title: try Title("Call Mum"), doDate: thursday, priority: .p2)
    let server = FakeServer(today: thursday, actions: [action])
    let store = AppStore(repository: server) { thursday }
    await store.load()
    store.show(.action(action.id), under: .zero)
    return (store, server, action)
}

@MainActor private func eventually(_ isTrue: () async -> Bool) async throws {
    for _ in 0..<2_000 {
        if await isTrue() { return }
        try await Task.sleep(for: .milliseconds(1))
    }
    Issue.record("it never happened")
}

@MainActor @Test func movingAnActionSavesWhatIsTypedInItsMenuFirst() async throws {
    let (store, server, action) = try await openMenu()
    store.type("Call Dad", in: .title, of: action)
    store.type("3:30 pm", in: .time, of: action)
    await store.move(action, to: thursday.adding(1))
    let moved = await server.actions.first
    #expect(moved?.title.text == "Call Dad")
    #expect(moved?.time?.text == "15:30")
    #expect(moved?.doDate == thursday.adding(1))
    #expect(store.notice?.text == "Moved to tomorrow")
    // The move was the last change, and each text is one change.
    await store.undo()
    #expect(await server.actions.first?.doDate == thursday)
    #expect(await server.actions.first?.title.text == "Call Dad")
    await store.undo()
    await store.undo()
    #expect(await server.actions.first?.title.text == "Call Mum")
    #expect(!store.canUndo)
}

@MainActor @Test func everyWayOutOfTheMenuSavesTheTitle() async throws {
    let ways: [@MainActor (AppStore) -> Void] = [
        { $0.closePanel() }, { _ = $0.closeTopmost() }, { $0.go(.trackers) }, { $0.planAction() },
    ]
    for leave in ways {
        let (store, server, action) = try await openMenu()
        store.type("Call Dad", in: .title, of: action)
        leave(store)
        try await eventually { await server.actions.first?.title.text == "Call Dad" }
        try await eventually { !store.hasUnsavedText }
    }
}

@MainActor @Test func quittingSavesAnOpenMenuAndNamesWhatItCannotSave() async throws {
    let (store, server, action) = try await openMenu()
    store.type("Call Dad", in: .title, of: action)
    store.type("half three", in: .time, of: action)
    #expect(store.hasUnsavedText)
    #expect(await store.saveAllText() == ["Time of Call Dad"])
    #expect(await server.actions.first?.title.text == "Call Dad")
}

@MainActor @Test func aNoteIsSavedWithItsLinesAndTakenBackAtOnce() async throws {
    let (store, server, action) = try await openMenu()
    store.type("- the March visit\n- her knee\n", in: .note, of: action)
    store.closePanel()
    try await eventually { await server.actions.first?.note == "- the March visit\n- her knee" }
    try await eventually { !store.hasUnsavedText }
    #expect(store.typedText(in: .note, of: action) == "")
    await store.undo()
    #expect(await server.actions.first?.note == "")
}

@MainActor @Test func aTitleTypedWhileTheServerIsAwayIsSavedOnceItIsBack() async throws {
    let (store, server, action) = try await openMenu()
    await server.set(isAway: true)
    store.type("Call Dad", in: .title, of: action)
    store.closePanel()
    // The failure gets its text when the save has ended.
    try await eventually { store.isRefused(.action(action.id)) }
    #expect(store.typedText(in: .title, of: action) == "Call Dad")
    await server.set(isAway: false)
    await store.tick()
    #expect(await server.actions.first?.title.text == "Call Dad")
    #expect(!store.hasUnsavedText)
}

@MainActor @Test func whatIsTypedWhileTheTitleSavesStays() async throws {
    let (store, server, action) = try await openMenu()
    store.type("Call D", in: .title, of: action)
    await server.hold(.rename)
    let save = Task { await store.saveTyped(in: action.id) }
    try await eventually { await server.waiting(.rename) == 1 }
    store.type("Call Dad", in: .title, of: action)
    await server.release(.rename)
    _ = await save.value
    #expect(await server.actions.first?.title.text == "Call D")
    #expect(store.typedText(in: .title, of: action) == "Call Dad")
}
