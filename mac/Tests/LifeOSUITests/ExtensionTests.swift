import AppKit
import LifeOSDomain
import Testing

@testable import LifeOSUI

private let thursday = Day(iso: "2027-01-28")!

@MainActor private func open(_ extensions: Set<Extension> = [.shortcutHints], save: @escaping (Set<Extension>) -> Void = { _ in }) -> AppStore {
    AppStore(repository: FakeServer(today: thursday), extensions: extensions, saveExtensions: save) { thursday }
}
private func event(_ type: NSEvent.EventType, at time: TimeInterval) -> NSEvent {
    type == .keyDown
        ? NSEvent.keyEvent(
            with: type, location: .zero, modifierFlags: .command, timestamp: time, windowNumber: 0, context: nil, characters: "4",
            charactersIgnoringModifiers: "4", isARepeat: false, keyCode: 21)!
        : NSEvent.mouseEvent(
            with: type, location: .zero, modifierFlags: [], timestamp: time, windowNumber: 0, context: nil, eventNumber: 0, clickCount: 1,
            pressure: 0)!
}

@MainActor @Test(arguments: [
    (PaletteCommand.ID.focus, "⌘1 opens Focus Zone"), (.alignment, "⌘2 opens Alignment Zone"), (.cycles, "⌘3 opens Cycles"),
    (.knowledge, "⌘4 opens Knowledge"), (.newAction, "⌘N starts a new Action"), (.search, "⌘F searches"),
    (.complete, "Space completes the selected Action"), (.openMenu, "Return opens the menu of the selected Action"),
    (.drop, "Delete drops the selected Action"), (.move, "Return moves the selected Actions"),
    (.theme, "⇧⌘L switches between light and dark"), (.zoomIn, "⌘+ zooms in"), (.zoomOut, "⌘− zooms out"),
    (.actualSize, "⌘0 shows the actual size"), (.palette, "⇧⌘P opens the command palette"),
])
func aClickTeachesTheKeys(_ id: PaletteCommand.ID, _ hint: String) {
    let store = open()
    store.didByHand(id, event: event(.leftMouseUp, at: 100), now: 100.1)
    #expect(store.hint?.text == "Next time: \(hint)")
}

@MainActor @Test func onlyAClickJustNowTeaches() {
    let store = open()
    store.didByHand(.knowledge, event: event(.keyDown, at: 100), now: 100.1)
    store.didByHand(.knowledge, event: nil, now: 100.1)
    // VoiceOver pressed, some time after the last click.
    store.didByHand(.knowledge, event: event(.leftMouseUp, at: 100), now: 101.5)
    // It has no keys of its own.
    store.didByHand(.zen, event: event(.leftMouseUp, at: 100), now: 100.1)
    #expect(store.hint == nil)
    store.didByHand(.knowledge, event: event(.leftMouseUp, at: 100), now: 100.1)
    #expect(store.hint != nil)
}

@MainActor @Test func theSameHintWaitsTenMinutes() {
    let store = open()
    func click(_ id: PaletteCommand.ID, at time: TimeInterval) -> String? {
        store.didByHand(id, event: event(.leftMouseUp, at: time), now: time)
        return store.hint?.text
    }
    #expect(click(.complete, at: 1_000)?.contains("Space") == true)
    #expect(click(.knowledge, at: 1_001)?.contains("⌘4") == true, "another one does not wait")
    #expect(click(.complete, at: 1_599)?.contains("⌘4") == true)
    #expect(click(.complete, at: 1_600)?.contains("Space") == true)
}

@MainActor @Test func aCommandOfThePaletteTeachesItsKeysAlsoAfterReturn() {
    let store = open()
    store.run(store.command(.knowledge, in: nil)!)
    #expect(store.hint?.text == "Next time: ⌘4 opens Knowledge")
}

@MainActor @Test func theSwitchWorksAtOnceAndIsKept() {
    var kept: [String: Bool] = [:]
    let store = open { kept = Extension.choices(for: $0) }
    store.didByHand(.knowledge, event: event(.leftMouseUp, at: 100), now: 100)
    store.turn(.shortcutHints, on: false)
    #expect(store.hint == nil)
    store.didByHand(.search, event: event(.leftMouseUp, at: 101), now: 101)
    #expect(store.hint == nil)
    #expect(Extension.on(from: kept).isEmpty, "the next launch")
    store.turn(.shortcutHints, on: true)
    #expect(Extension.on(from: kept) == [.shortcutHints])
    #expect(Extension.on(from: [:]) == [.shortcutHints], "on at first")
}

@MainActor @Test func thePaletteOpensTheExtensionsAndHasNoRowForTheKeysOfTheList() async {
    let store = open()
    store.perform(.palette, in: nil)
    let titles = store.paletteCommands.map(\.title)
    #expect(titles.last == "Extensions…")
    store.palette?.text = "plug"
    store.run(store.highlighted!)
    guard case .extensions = store.dialog else { return #expect(Bool(false), "the form is open") }
    #expect(store.closeTopmost() && store.dialog == nil)
}
