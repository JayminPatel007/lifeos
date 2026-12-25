import AppKit
import LifeOSDomain
import Testing

@testable import LifeOSUI

private let thursday = Day(iso: "2027-01-28")!
private let health = LifeAspiration(id: RecordID(), title: "Health that lasts", isActive: true)
private let money = LifeAspiration(id: RecordID(), title: "Money without worry", isActive: true)
private let sailing = LifeAspiration(id: RecordID(), title: "Sail the coast", isActive: false)

@MainActor private func openPalette(
    actions: [Action] = [], cycle: DuoCycle? = nil, typing text: String = "", canRemind: Bool = false
) async -> (store: AppStore, server: FakeServer) {
    let alignment = Alignment(aspirations: [health, money, sailing], goals: [], projects: [], routines: [])
    let server = FakeServer(today: thursday, alignment: alignment, actions: actions, cycle: cycle)
    let reminding = canRemind ? Reminding(center: NoReminders(), isOn: false, save: { _ in }) { TimeOfDay(written: "8:00")! } : nil
    let store = AppStore(repository: server, reminding: reminding) { thursday }
    await store.load()
    store.perform(.palette, in: nil)
    store.palette?.text = text
    return (store, server)
}
@MainActor private final class NoReminders: ReminderCenter {
    func isAllowed() async -> Bool { true }
    func replace(with reminders: [Reminder]) async {}
}
/// Presses a key as the app does for one that no control has taken.
@MainActor @discardableResult private func press(_ key: UInt16, in store: AppStore) -> Bool {
    _ = NSApplication.shared
    let event = NSEvent.keyEvent(
        with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: 0, context: nil, characters: "",
        charactersIgnoringModifiers: "", isARepeat: false, keyCode: key)!
    return store.handle(event)
}
private let enter: UInt16 = 36, escape: UInt16 = 53, down: UInt16 = 125, up: UInt16 = 126

// MARK: Finding a command

@MainActor @Test(arguments: [
    ("week", "Go to Week"), ("today", "Go to today"), ("day", "Open End of day"), ("reflect", "Open End of day"),
    ("journal", "Open End of day"), ("weekly", "Open the weekly review"), ("yearly", "Open the annual review"),
    ("year", "Go to Year"), ("track", "Go to Trackers"), ("habits", "Go to Trackers"), ("pillars", "Go to Overview"),
    ("upkeep", "Go to Overview"), ("princ", "Go to Guiding Principles"), ("contacts", "Go to People"),
    ("focus", "Go to Focus Zone"), ("health", "Go to Health that lasts"), ("new", "New Action"), ("todo", "New Action"),
    ("na", "New Action"), ("habit", "Go to Trackers"), ("new r", "New Routine"), ("new duo", "New DuoCycle"), ("find", "Search"),
    ("light", "Switch to light"), ("dark", "Search for “dark”"), ("theme", "Switch to light"), ("notif", "Turn reminders on"),
    ("dentist", "Search for “dentist”"),
])
func theBestMatchIsHighlighted(_ typed: String, _ title: String) async {
    let (store, _) = await openPalette(typing: typed, canRemind: true)
    #expect(store.highlighted?.title == title)
    #expect(store.paletteCommands.last?.title == "Search for “\(typed)”")
}

@MainActor @Test func everyCommandShowsBeforeAnythingIsTyped() async {
    let (store, _) = await openPalette()
    let titles = store.paletteCommands.map(\.title)
    #expect(titles.prefix(4) == ["Open End of day", "Open the weekly review", "Open the annual review", "Go to today"])
    #expect(titles.contains("Go to Health that lasts") && titles.contains("Go to Money without worry"))
    // Inactive, none is over, no window to zoom, and an app that cannot remind.
    for title in ["Go to Sail the coast", "Open the last DuoCycle", "Zoom in", "Turn reminders on", "Command Palette…"] {
        #expect(!titles.contains(title), "\(title)")
    }
    let over = await openPalette(cycle: DuoCycle(start: Day(iso: "2026-11-09")!), canRemind: true).store
    #expect(over.paletteCommands.map(\.title).contains("Open the last DuoCycle"))
    #expect(over.paletteCommands.map(\.title).contains("Turn reminders on"))
}

@MainActor @Test func aMenuItemAndItsCommandHaveOneKey() async {
    let (store, _) = await openPalette()
    let menus: [(PaletteCommand.ID, item: String, command: String, key: String, shown: String)] = [
        (.focus, "Focus Zone", "Go to Focus Zone", "1", "⌘1"), (.alignment, "Alignment Zone", "Go to Alignment Zone", "2", "⌘2"),
        (.cycles, "Cycles", "Go to Cycles", "3", "⌘3"), (.knowledge, "Knowledge", "Go to Knowledge", "4", "⌘4"),
        (.search, "Search", "Search", "f", "⌘F"), (.newAction, "New Action", "New Action", "n", "⌘N"),
        (.theme, "Switch Light and Dark", "Switch to light", "L", "⇧⌘L"), (.zoomIn, "Zoom In", "Zoom in", "+", "⌘+"),
        (.zoomOut, "Zoom Out", "Zoom out", "-", "⌘−"), (.actualSize, "Actual Size", "Actual size", "0", "⌘0"),
        (.palette, "Command Palette…", "Command Palette…", "P", "⇧⌘P"),
    ]
    for menu in menus {
        let command = store.command(menu.0, in: nil)
        #expect(command?.menuTitle == menu.item)
        #expect(command?.title == menu.command)
        #expect(command?.shortcut?.key == menu.key)
        #expect(command?.shortcut?.text == menu.shown)
    }
    #expect(Set(menus.map(\.key)).count == menus.count, "no two have the same key")
}

@MainActor @Test func zoomCommandsShowWhileThereIsMoreToZoom() async {
    let store = AppStore(repository: FakeServer(today: thursday)) { thursday }
    let window = ZoomWindow(RootView(store: store), zoom: .actualSize) { _ in }
    store.perform(.palette, in: window)
    let atFirst = store.paletteCommands.map(\.title)
    #expect(!atFirst.contains("Zoom out") && !atFirst.contains("Actual size"))
    guard window.canZoomIn else { return }  // no room for it on a small screen
    #expect(atFirst.contains("Zoom in"))
    store.run(store.command(.zoomIn, in: window)!)
    #expect(window.zoom.percent == 110 && store.palette == nil)
    store.perform(.palette, in: window)
    #expect(store.paletteCommands.map(\.title).contains("Actual size"))
}

// MARK: The keys

@MainActor @Test func returnDoesNothingUntilARowIsHighlighted() async throws {
    let dentist = Action(title: try Title("Dentist"), doDate: thursday, priority: .p2)
    let (store, server) = await openPalette(actions: [dentist])
    store.selection = dentist.id
    #expect(press(enter, in: store), "Return stays in the palette")
    #expect(store.palette != nil && store.place == .day(thursday) && store.keyRequest == nil)
    #expect(await server.actions.first?.isOpen == true)
    press(down, in: store)
    #expect(store.highlighted?.title == "Complete", "those of the selected Action come first")
    press(down, in: store)
    press(down, in: store)
    press(up, in: store)
    #expect(store.highlighted?.title == "Star")
}

@MainActor @Test func theHighlightStaysOnTheListAndGoesBackToTheBestMatch() async {
    let (store, _) = await openPalette(typing: "week")
    press(up, in: store)
    #expect(store.highlighted?.title == "Go to Week")
    for _ in 0..<9 { press(down, in: store) }
    #expect(store.highlighted?.title == "Search for “week”")
    store.palette?.text = "weekl"
    #expect(store.highlighted?.title == "Open the weekly review")
    store.palette?.text = "  "
    #expect(store.highlighted == nil)
}

@MainActor @Test func returnClosesThePaletteAndRunsTheCommand() async {
    let (store, _) = await openPalette(typing: "week")
    press(enter, in: store)
    #expect(store.palette == nil && store.place == .week(thursday.monday))
}

@MainActor @Test func escapeClosesOnlyThePalette() async throws {
    let dentist = Action(title: try Title("Dentist"), doDate: thursday, priority: .p2)
    let (store, _) = await openPalette(actions: [dentist])
    store.closePalette()
    store.selection = dentist.id
    store.isEndOfDayOpen = true
    store.perform(.palette, in: nil)
    #expect(store.isEndOfDayOpen)
    press(escape, in: store)
    #expect(store.palette == nil && store.isEndOfDayOpen && store.selection == dentist.id)
    store.perform(.palette, in: nil)
    store.perform(.palette, in: nil)
    #expect(store.palette == nil, "the shortcut again closes it")
}

@MainActor @Test func theSelectedActionGetsTheKeyboardOnlyOnceThePaletteHasClosed() async throws {
    let dentist = Action(title: try Title("Dentist"), doDate: thursday, priority: .p2)
    let (store, _) = await openPalette(actions: [dentist])
    store.closePalette()
    store.selection = dentist.id
    store.show(.action(dentist.id), under: .zero)
    store.perform(.palette, in: nil)
    #expect(store.panels.isEmpty && store.keyRequest == nil)
    store.closePalette()
    #expect(store.keyRequest == .actionList)
    store.perform(.palette, in: nil)
    store.palette?.text = "new action"
    press(enter, in: store)
    #expect(store.keyRequest == .newAction)
}

// MARK: What is open

@MainActor @Test func aFormWithSomethingTypedAsksFirst() async {
    let (store, _) = await openPalette()
    store.closePalette()
    store.dialog = .topic(editing: nil, title: "")
    store.perform(.palette, in: nil)
    #expect(store.dialog == nil && store.palette != nil, "nothing was typed")
    store.closePalette()
    store.dialog = .topic(editing: nil, title: "Bread")
    store.perform(.palette, in: nil)
    #expect(store.palette == nil && store.isAskingToDiscard && store.dialog != nil)
}

@MainActor @Test func undoWaitsBehindThePalette() async throws {
    let dentist = Action(title: try Title("Dentist"), doDate: thursday, priority: .p2)
    let (store, _) = await openPalette(actions: [dentist])
    store.closePalette()
    await store.toggleDone(dentist)
    #expect(store.canUndo)
    store.perform(.palette, in: nil)
    #expect(!store.canUndo)
    store.closePalette()
    #expect(store.canUndo)
}

@MainActor @Test func whileTheServerIsAwayOnlyWhatSavesIsOff() async {
    let (store, server) = await openPalette(typing: "new topic")
    await server.set(isAway: true)
    for _ in 1...3 { await store.tick() }
    press(enter, in: store)
    #expect(store.palette != nil && store.dialog == nil)
    store.palette?.text = ""
    #expect(store.paletteCommands.filter { !store.canRun($0) }.map(\.title) == [
        "New Action", "New Routine", "New DuoCycle", "New Topic", "New NeuroBit", "New person",
    ])
    store.palette?.text = "topics"
    press(enter, in: store)
    #expect(store.place == .topics)
}

// MARK: Where the commands lead

@MainActor @Test(arguments: [
    ("overview", AppStore.Place.overview), ("guiding", .principles()), ("trackers", .trackers()), ("remembrance", .remembrance(2027)),
    ("annual", .annualReview(2027)), ("health", .aspiration(health.id)), ("cycles", .week(thursday.monday)), ("knowledge", .topics),
])
func aCommandOpensItsScreen(_ typed: String, _ place: AppStore.Place) async {
    let (store, _) = await openPalette(typing: typed)
    press(enter, in: store)
    #expect(store.place == place)
}

@MainActor @Test(arguments: [
    ("new routine", AppStore.Place.overview), ("new duo", .duoCycle), ("new topic", .topics), ("new neuro", .neuroBits), ("new person", .people),
])
func aNewRecordOpensItsFormOnTheScreenThatHasIt(_ typed: String, _ place: AppStore.Place) async {
    let (store, _) = await openPalette(typing: typed)
    press(enter, in: store)
    #expect(store.place == place && store.dialog != nil)
}

@MainActor @Test func theReviewsAreOfWhatIsOpen() async {
    let (store, _) = await openPalette()
    func run(_ typed: String, on place: AppStore.Place) {
        store.go(place)
        store.perform(.palette, in: nil)
        store.palette?.text = typed
        press(enter, in: store)
    }
    let july = Day(iso: "2026-07-13")!
    run("end of day", on: .day(july))
    #expect(store.place == .day(july) && store.isEndOfDayOpen)
    run("end of day", on: .day(thursday.adding(1)))
    #expect(store.place == .day(thursday) && store.isEndOfDayOpen, "a coming day has none")
    run("weekly", on: .week(july))
    #expect(store.place == .week(july) && store.isReviewOpen)
    run("weekly", on: .topics)
    #expect(store.place == .week(july) && store.isReviewOpen, "where Week was left")
    run("annual", on: .year(2026))
    #expect(store.place == .annualReview(2026))
}

@MainActor @Test func theLastRowSearchesForWhatIsTyped() async {
    let (store, _) = await openPalette(typing: "dentist")
    press(enter, in: store)
    #expect(store.place.zone == .knowledge && store.search == "dentist" && store.palette == nil)
}

// MARK: The selected Actions

/// The titles of the commands that change an Action.
@MainActor private func offered(_ action: Action, on day: Day = thursday, _ actions: [Action]? = nil) async -> [String] {
    let (store, _) = await openPalette(actions: actions ?? [action])
    store.closePalette()
    if day != store.day {
        store.go(.day(day))
        await store.opening?.value
    }
    store.selection = action.id
    store.perform(.palette, in: nil)
    return store.paletteCommands.filter { $0.group == .selection }.map(\.title)
}

@MainActor @Test func theCommandsForAnActionFollowTheRulesOfDay() async throws {
    let monday = "Move to Monday, 1 February"
    let open = Action(title: try Title("Dentist"), doDate: thursday, priority: .p2)
    #expect(await offered(open) == ["Complete", "Star", "Open the menu", "Move to tomorrow", monday, "Mark waiting", "Drop"])
    let late = Action(title: try Title("Dentist"), doDate: thursday.adding(-1), priority: .p2)
    #expect(await offered(late) == ["Complete", "Star", "Open the menu", "Move to today", "Move to tomorrow", monday, "Mark waiting", "Drop"])
    let done = Action(title: try Title("Dentist"), doDate: thursday, priority: .p2, completedOn: thursday)
    #expect(await offered(done) == ["Reopen", "Star", "Open the menu"])
    let dropped = Action(title: try Title("Dentist"), doDate: thursday, priority: .p2, droppedOn: thursday)
    #expect(await offered(dropped).first == "Restore")
    #expect(await !offered(dropped).contains("Drop"))
    let past = thursday.adding(-1)
    #expect(await offered(late, on: past) == ["Complete"])
    let wasDone = Action(title: try Title("Dentist"), doDate: past, priority: .p2, completedOn: past)
    #expect(await offered(wasDone, on: past) == ["Reopen"])
}

@MainActor @Test func whatARoutineWillBringHasNoCommands() async throws {
    let routine = Routine(
        id: RecordID(), goal: nil, title: "Take the bins out", status: .active, days: .weekly(Weekdays(iso: [2, 5])), startsOn: nil,
        createdOn: thursday.adding(-30))
    let friday = thursday.adding(1)
    let server = FakeServer(today: thursday, alignment: Alignment(aspirations: [], goals: [], projects: [], routines: [routine]))
    let store = AppStore(repository: server) { thursday }
    store.go(.day(friday))
    await store.opening?.value
    let expected = try #require(store.plan?.actions.first { $0.isExpected })
    store.selection = expected.id
    store.perform(.palette, in: nil)
    #expect(!store.paletteCommands.contains { $0.group == .selection })
}

@MainActor @Test func nothingSelectedHasNoCommandsAndSeveralHaveTheirOwn() async throws {
    let a = Action(title: try Title("A"), doDate: thursday, priority: .p1), b = Action(title: try Title("B"), doDate: thursday, priority: .p2)
    let (store, server) = await openPalette(actions: [a, b])
    #expect(!store.paletteCommands.contains { $0.group == .selection })
    store.closePalette()
    store.select(a.id)
    store.extendSelection(to: b.id)
    store.perform(.palette, in: nil)
    let commands = store.paletteCommands.filter { $0.group == .selection }
    #expect(commands.map(\.title) == ["Complete", "Move to tomorrow", "Move to Monday, 1 February", "Drop"])
    #expect(Set(commands.map(\.subject)) == ["2 selected"])
    store.palette?.text = "tom"
    press(enter, in: store)
    for _ in 0..<2_000 where await server.actions.contains(where: { $0.doDate == thursday }) { try await Task.sleep(for: .milliseconds(1)) }
    #expect(await server.actions.map(\.doDate) == [thursday.adding(1), thursday.adding(1)])
}

@MainActor @Test(arguments: [
    ("today", "Go to today"), ("tom", "Move to tomorrow"), ("star", "Star"), ("done", "Complete"), ("delete", "Drop"),
    ("next week", "Move to Monday, 1 February"), ("rename", "Open the menu"), ("blocked", "Mark waiting"), ("note", "Open the weekly review"),
    ("new", "New Action"),
])
func aChangeToAnActionComesAfterEveryOtherMatch(_ typed: String, _ title: String) async throws {
    let late = Action(title: try Title("Dentist"), doDate: thursday.adding(-1), priority: .p2)
    let (store, _) = await openPalette(actions: [late])
    store.closePalette()
    store.selection = late.id
    store.perform(.palette, in: nil)
    store.palette?.text = typed
    #expect(store.highlighted?.title == title)
}

@MainActor @Test func aCommandForAnActionShowsAsOffWhileTheServerIsAway() async throws {
    let dentist = Action(title: try Title("Dentist"), doDate: thursday, priority: .p2)
    let (store, server) = await openPalette(actions: [dentist])
    store.closePalette()
    store.selection = dentist.id
    await server.set(isAway: true)
    for _ in 1...3 { await store.tick() }
    store.perform(.palette, in: nil)
    let commands = store.paletteCommands.filter { $0.group == .selection }
    #expect(commands.count == 7 && commands.allSatisfy { !store.canRun($0) })
}
