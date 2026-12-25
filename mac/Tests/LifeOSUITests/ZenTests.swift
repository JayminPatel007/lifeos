import AppKit
import LifeOSDomain
import Testing

@testable import LifeOSUI

private let thursday = Day(iso: "2027-01-28")!

@MainActor private func openDay() async throws -> (store: AppStore, server: FakeServer, dentist: Action) {
    let dentist = Action(title: try Title("Dentist"), doDate: thursday, priority: .p2)
    let server = FakeServer(today: thursday, actions: [dentist])
    let store = AppStore(repository: server) { thursday }
    await store.load()
    return (store, server, dentist)
}
@MainActor private func pressEscape(in store: AppStore) {
    _ = NSApplication.shared
    let event = NSEvent.keyEvent(
        with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: 0, context: nil, characters: "",
        charactersIgnoringModifiers: "", isARepeat: false, keyCode: 53)!
    _ = store.handle(event)
}

@MainActor @Test func escapeLeavesZenModeAfterEverythingElse() async throws {
    let (store, _, dentist) = try await openDay()
    #expect(!store.isZen, "the app starts without it")
    store.perform(.zen, in: nil)
    store.selection = dentist.id
    store.show(.action(dentist.id), under: .zero)
    pressEscape(in: store)
    #expect(store.panels.isEmpty && store.selection == dentist.id && store.isZen)
    pressEscape(in: store)
    #expect(store.selection == nil && store.isZen)
    pressEscape(in: store)
    #expect(!store.isZen)
}

@MainActor @Test func thePaletteTurnsZenModeOnAndOffAndItStaysOnOtherScreens() async throws {
    let (store, _, _) = try await openDay()
    func run(_ typed: String) {
        store.perform(.palette, in: nil)
        store.palette?.text = typed
        if let command = store.highlighted { store.run(command) }
    }
    store.perform(.palette, in: nil)
    store.palette?.text = "zen"
    #expect(store.highlighted?.title == "Turn zen mode on")
    store.closePalette()
    run("zen")
    #expect(store.isZen && store.command(.zen, in: nil)?.isOn == true)
    run("topics")
    #expect(store.isZen && store.place == .topics)
    store.perform(.palette, in: nil)
    store.palette?.text = "zen"
    #expect(store.highlighted?.title == "Turn zen mode off")
    store.closePalette()
    run("zen")
    #expect(!store.isZen)
}

@MainActor @Test func zenModeSavesTheReflectionThatItHides() async throws {
    let (store, server, _) = try await openDay()
    store.reflection = "Slept well."
    store.isZen = true
    for _ in 0..<2_000 where await server.entries[thursday]?.reflection != "Slept well." { try await Task.sleep(for: .milliseconds(1)) }
    #expect(await server.entries[thursday]?.reflection == "Slept well.")
}
