import AppKit
import LifeOSDomain
import Testing

@testable import LifeOSUI

private let thursday = Day(iso: "2027-01-28")!
private let autumn = DuoCycle(id: RecordID(), start: Day(iso: "2026-10-05")!, priorities: [.init(title: "Run a 10K")], version: 1)

/// Every place that keeps a long text and saves it by itself.
enum Page: CaseIterable {
    case reflection, weeklyNotes, duoCycleReview, annualReview

    fileprivate var place: AppStore.Place {
        switch self {
        case .reflection: .day(thursday)
        case .weeklyNotes: .week(thursday.monday)
        case .duoCycleReview: .duoCycle
        case .annualReview: .annualReview(2027)
        }
    }
    private var writing: AppStore.Writing {
        switch self {
        case .reflection: .day(thursday)
        case .weeklyNotes: .week(thursday.monday)
        case .duoCycleReview: .duoCycle(autumn.id)
        case .annualReview: .annualReview(2027)
        }
    }
    @MainActor fileprivate func type(_ text: String, in store: AppStore) {
        switch self {
        case .reflection: store.reflection = text
        case .weeklyNotes: store.notes = text
        case .duoCycleReview: store.write(text, about: autumn.id)
        case .annualReview: store.annual.lessons = text
        }
    }
    /// What leaving the field does.
    @MainActor fileprivate func leave(in store: AppStore) async { await store.saveText(on: [writing]).value }
    @MainActor fileprivate func status(in store: AppStore) -> String? { store.status(of: writing) }
    @MainActor fileprivate func complete(in store: AppStore) async {
        switch self {
        case .reflection: break
        case .weeklyNotes: await store.changeReview { $0.complete() }
        case .duoCycleReview: await store.changeReview(of: autumn.id) { $0.complete() }
        case .annualReview: await store.changeAnnual { $0.complete() }
        }
    }
    fileprivate func stored(on server: FakeServer) async -> String? {
        switch self {
        case .reflection: await server.entries[thursday]?.reflection
        case .weeklyNotes: await server.weeks[thursday.monday]?.notes
        case .duoCycleReview: await server.cycleReviews[autumn.id]?.notes
        case .annualReview: await server.years[2027]?.lessons
        }
    }
}

@MainActor private func open(
    _ page: Page = .reflection, actions: [Action] = [], trackers: [Tracker] = []
) async -> (store: AppStore, server: FakeServer) {
    let server = FakeServer(today: thursday, actions: actions, cycle: autumn, trackers: trackers)
    let store = AppStore(repository: server) { thursday }
    await store.load()
    store.go(page.place)
    await store.load()
    return (store, server)
}
/// Presses a key as the app does for one that no control has taken.
@MainActor private func press(_ key: UInt16, _ letter: String = "", _ flags: NSEvent.ModifierFlags = .command, in store: AppStore) -> Bool {
    _ = NSApplication.shared
    let event = NSEvent.keyEvent(
        with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, characters: letter,
        charactersIgnoringModifiers: letter, isARepeat: false, keyCode: key)!
    return store.handle(event)
}
private let enter: UInt16 = 36, keypadEnter: UInt16 = 76
@MainActor private func pressSave(in store: AppStore) -> Bool { press(1, "s", in: store) }
/// Ends once every save that was asked for has.
@MainActor private func saves(of store: AppStore) async { await store.saveText(on: []).value }

// MARK: What it says about the text

@MainActor @Test(arguments: Page.allCases) func typingWarnsOfNoLoss(on page: Page) async {
    let (store, server) = await open(page)
    page.type("Slow start.", in: store)
    #expect(page.status(in: store) == nil)
    await page.leave(in: store)
    #expect(page.status(in: store) == "Saved")
    #expect(await page.stored(on: server) == "Slow start.")
    page.type("Slow start, good finish.", in: store)
    #expect(page.status(in: store) == nil, "what is typed after a save is not saved")
}

@MainActor @Test(arguments: Page.allCases) func aRefusedSaveIsToldUntilTheTextIsSaved(on page: Page) async {
    let (store, server) = await open(page)
    await server.refuseText("The disk is full")
    page.type("Slow start.", in: store)
    await page.leave(in: store)
    #expect(page.status(in: store) == "Not saved yet")
    #expect(store.failure?.message == "The disk is full")
    page.type("Slow start, good finish.", in: store)
    #expect(page.status(in: store) == "Not saved yet")
    // It takes the message away, and not what is said about the text.
    await store.change { (_, _) async throws(ServerRefusal) in }
    #expect(store.failure == nil && page.status(in: store) == "Not saved yet")
    await server.refuseText(nil)
    await page.leave(in: store)
    #expect(page.status(in: store) == "Saved")
    #expect(await page.stored(on: server) == "Slow start, good finish.")
}

@MainActor @Test(arguments: Page.allCases) func textThatWaitsForTheServerIsTold(on page: Page) async {
    let (store, server) = await open(page)
    await server.set(isAway: true)
    page.type("Slow start.", in: store)
    await page.leave(in: store)
    #expect(page.status(in: store) == "Not saved yet", "a save that did not get there")
    await server.set(isAway: false)
    await store.tick()
    await saves(of: store)
    #expect(page.status(in: store) == "Saved")
    #expect(await page.stored(on: server) == "Slow start.")
}

@MainActor @Test(arguments: Page.allCases) func typingWhileTheServerIsAwayIsTold(on page: Page) async {
    let (store, server) = await open(page)
    await server.set(isAway: true)
    for _ in 0..<3 { await store.tick() }
    #expect(store.isUnreachable && page.status(in: store) == nil, "nothing typed, so nothing waits")
    page.type("Slow start.", in: store)
    #expect(page.status(in: store) == "Not saved yet")
}

@MainActor @Test(arguments: [Page.weeklyNotes, .duoCycleReview, .annualReview])
func textThatWasRefusedWithItsReviewIsTold(on page: Page) async {
    let (store, server) = await open(page)
    await server.refuseText("The disk is full")
    page.type("Slow start.", in: store)
    await page.complete(in: store)
    #expect(page.status(in: store) == "Not saved yet")
}

@MainActor @Test func aTextThatSomeoneElseChangedIsTold() async throws {
    let (store, server) = await open()
    store.reflection = "Mine."
    _ = try await server.save(DailyEntry(date: thursday, reflection: "Theirs."))
    store.saveOpenText()
    await saves(of: store)
    #expect(store.conflict != nil && store.textStatus == "Not saved yet" && store.reflection == "Mine.")
    await store.reload()
    #expect(store.textStatus == nil && store.reflection == "Theirs.")
    store.reflection = "Theirs, and mine."
    #expect(store.textStatus == nil, "the failure is of the text that is gone")
}

// MARK: From the footer of Day into End of day, and back

private let sleep = Tracker(name: "Sleep", kind: .number(unit: "h", decimals: 1))

@MainActor @Test func openingEndOfDaySavesWhatIsTypedInTheFooter() async {
    let (store, server) = await open(trackers: [sleep])
    store.reflection = "Slow start."
    store.typeNumber("7.4", for: sleep)
    store.isEndOfDayOpen = true
    await saves(of: store)
    #expect(await server.entries[thursday]?.reflection == "Slow start.")
    #expect(await server.values[thursday]?[sleep.id] == .number("7.4"))
    #expect(store.reflection == "Slow start." && store.numberText(for: sleep) == "7.4", "the panel goes on from there")
}

@MainActor @Test func aNumberThatCannotBeSavedGoesAlongWithItsError() async {
    let (store, server) = await open(trackers: [sleep])
    store.typeNumber("7:15", for: sleep)
    #expect(store.numberError(for: sleep) == nil, "half a number is no error")
    store.isEndOfDayOpen = true
    await saves(of: store)
    #expect(store.numberText(for: sleep) == "7:15" && store.numberError(for: sleep) == "Not a number")
    store.isEndOfDayOpen = false
    await saves(of: store)
    #expect(store.numberText(for: sleep) == "7:15" && store.numberError(for: sleep) == "Not a number")
    #expect(await server.values[thursday]?[sleep.id] == nil)
}

@MainActor @Test func aRefusedReflectionIsToldInThePanelToo() async {
    let (store, server) = await open()
    await server.refuseText("The disk is full")
    store.reflection = "Slow start."
    store.isEndOfDayOpen = true
    await saves(of: store)
    #expect(store.textStatus == "Not saved yet" && store.reflection == "Slow start.")
}

// MARK: Keys

@MainActor @Test(arguments: [enter, keypadEnter]) func commandReturnIsDoneWithTheDay(key: UInt16) async {
    let (store, server) = await open()
    #expect(!press(key, in: store), "nothing to be done with yet")
    store.isEndOfDayOpen = true
    store.reflection = "Slow start.\nGood finish."
    #expect(press(key, in: store) && !store.isEndOfDayOpen)
    await saves(of: store)
    #expect(await server.entries[thursday]?.reflection == "Slow start.\nGood finish.")
    #expect(store.textStatus == "Saved")
}

@MainActor @Test func aRefusedReflectionIsStillToldAfterTheDayIsClosed() async {
    let (store, server) = await open()
    await server.refuseText("The disk is full")
    store.isEndOfDayOpen = true
    store.reflection = "Slow start."
    #expect(press(enter, in: store) && !store.isEndOfDayOpen)
    await saves(of: store)
    #expect(store.textStatus == "Not saved yet" && store.reflection == "Slow start.")
}

@MainActor @Test func commandReturnIsForWhatIsOnTop() async throws {
    let dentist = Action(title: try Title("Dentist"), doDate: thursday, priority: .p2)
    let (store, _) = await open(actions: [dentist])
    store.isEndOfDayOpen = true
    store.show(.move([dentist.id]), under: .zero)
    #expect(!press(enter, in: store) && store.isEndOfDayOpen)
    store.closePanels()
    store.perform(.palette, in: nil)
    #expect(!press(enter, in: store) && store.isEndOfDayOpen)
    store.closePalette()
    #expect(!press(enter, "", [.command, .shift], in: store) && store.isEndOfDayOpen)
    #expect(press(enter, in: store) && !store.isEndOfDayOpen)
}

@MainActor @Test(arguments: Page.allCases) func commandSSavesAndLeavesEverythingOpen(on page: Page) async {
    let (store, server) = await open(page)
    if page == .reflection { store.isEndOfDayOpen = true }
    page.type("Slow start.", in: store)
    #expect(pressSave(in: store))
    await saves(of: store)
    #expect(await page.stored(on: server) == "Slow start.")
    #expect(page.status(in: store) == "Saved")
    #expect(store.isEndOfDayOpen == (page == .reflection))
}

@MainActor @Test func commandSSavesTheTitleInTheActionMenu() async throws {
    let dentist = Action(title: try Title("Dentist"), doDate: thursday, priority: .p2)
    let (store, server) = await open(actions: [dentist])
    store.show(.action(dentist.id), under: .zero)
    store.type("Dentist at noon", in: .title, of: dentist)
    try #require(pressSave(in: store))
    while store.hasUnsavedText { await Task.yield() }
    #expect(await server.actions.first?.title.text == "Dentist at noon")
    #expect(!store.panels.isEmpty)
}

@MainActor @Test func commandSLeavesAFormToItsButton() async {
    let (store, _) = await open()
    store.dialog = .extensions
    #expect(!pressSave(in: store) && store.dialog != nil)
}
