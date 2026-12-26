import AppKit
import LifeOSDomain
import Testing

@testable import LifeOSUI

private let thursday = Day(iso: "2027-01-28")!
private let health = LifeAspiration(id: RecordID(), title: "Health that lasts", isActive: true)
private let money = LifeAspiration(id: RecordID(), title: "Money without worry", isActive: true)
private let sailing = LifeAspiration(id: RecordID(), title: "Sail the coast", isActive: false)

@MainActor private func openPalette(
    actions: [Action] = [], cycle: DuoCycle? = nil, typing text: String = "", canRemind: Bool = false,
    backups: FakeBackups? = nil
) async -> (store: AppStore, server: FakeServer) {
    let alignment = Alignment(aspirations: [health, money, sailing], goals: [], projects: [], routines: [])
    let server = FakeServer(today: thursday, alignment: alignment, actions: actions, cycle: cycle)
    let reminding = canRemind ? Reminding(center: NoReminders(), isOn: false, save: { _ in }) { TimeOfDay(written: "8:00")! } : nil
    let store = AppStore(repository: server, reminding: reminding, backups: backups) { thursday }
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
    ("dentist", "Search for “dentist”"), ("book", "New NeuroBit"), ("add a book", "New NeuroBit"), ("add an article", "New NeuroBit"),
    ("podcast", "New NeuroBit"), ("course", "New NeuroBit"), ("video", "New NeuroBit"), ("hide", "Turn zen mode on"),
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
        "New Action", "New Goal…", "New Routine", "New DuoCycle", "New Topic", "New NeuroBit", "New person",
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
    #expect(await offered(open) == ["Complete", "Star", "Open the menu", "Move to tomorrow", monday, "Move to a date…", "Set priority…", "Mark waiting", "Drop"])
    let late = Action(title: try Title("Dentist"), doDate: thursday.adding(-1), priority: .p2)
    #expect(await offered(late) == ["Complete", "Star", "Open the menu", "Move to today", "Move to tomorrow", monday, "Move to a date…", "Set priority…", "Mark waiting", "Drop"])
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
    #expect(commands.map(\.title) == ["Complete", "Move to tomorrow", "Move to Monday, 1 February", "Move to a date…", "Drop"])
    #expect(Set(commands.map(\.subject)) == ["2 selected"])
    store.palette?.text = "tom"
    press(enter, in: store)
    for _ in 0..<2_000 where await server.actions.contains(where: { $0.doDate == thursday }) { try await Task.sleep(for: .milliseconds(1)) }
    #expect(await server.actions.map(\.doDate) == [thursday.adding(1), thursday.adding(1)])
}

@MainActor @Test func movingSaysHowFullTheDayIs() async throws {
    func due(_ days: Int) throws -> Action { Action(title: try Title("Due"), doDate: thursday.adding(days), priority: .p2) }
    let late = try due(-1)
    let (store, _) = await openPalette(actions: [late] + (try [0, 0, 1, 1, 1].map(due)))
    store.closePalette()
    func notes() -> [String: String] {
        store.perform(.palette, in: nil)
        defer { store.closePalette() }
        store.palette?.text = "move to"
        return Dictionary(uniqueKeysWithValues: store.paletteCommands.filter { $0.group == .selection }.map { ($0.title, $0.note) })
    }
    store.select(late.id)
    let planned = ["Move to today": "2 planned", "Move to tomorrow": "3 planned", "Move to Monday, 1 February": "0 planned", "Move to a date…": ""]
    #expect(notes() == planned)
    store.extendSelection(to: try #require(store.plan?.actions.first).id)
    #expect(store.severalSelected.count == 3)
    #expect(notes() == planned)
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
    #expect(commands.count == 9 && commands.allSatisfy { !store.canRun($0) })
}

// MARK: One more thing

/// Runs the command that `text` finds, which then asks.
@MainActor private func ask(_ text: String, in store: AppStore) {
    if store.palette == nil { store.perform(.palette, in: nil) }
    store.palette?.text = text
    press(enter, in: store)
}
@MainActor private func openLife(
    _ actions: [Action] = [], goals: [Goal] = [], projects: [Project] = [], routines: [Routine] = [], people: [Person] = []
) async -> (store: AppStore, server: FakeServer) {
    let alignment = Alignment(aspirations: [health, money, sailing], goals: goals, projects: projects, routines: routines)
    let server = FakeServer(today: thursday, alignment: alignment, actions: actions, people: people)
    let store = AppStore(repository: server) { thursday }
    await store.load()
    return (store, server)
}
private func goal(_ title: String, _ aspiration: LifeAspiration, _ status: Goal.Status = .active) -> Goal {
    Goal(id: RecordID(), aspiration: aspiration.id, title: title, target: thursday.adding(150), status: status, createdOn: thursday.adding(-30))
}

@MainActor @Test func aNewProjectAsksForItsGoal() async throws {
    let run = goal("Run a 10K", health), save = goal("Six months of savings", money)
    let (store, _) = await openLife(goals: [run, save, goal("Old", health, .completed)])
    ask("new proj", in: store)
    #expect(store.palette?.question?.prompt == "Which Goal?")
    #expect(store.palette?.text == "" && store.highlighted == nil, "Return does nothing yet")
    #expect(store.paletteCommands.map(\.title) == ["Run a 10K", "Six months of savings"])
    press(enter, in: store)
    #expect(store.palette != nil && store.dialog == nil)
    store.palette?.text = "savings"
    #expect(store.paletteCommands.map(\.subject) == ["Money without worry"])
    press(enter, in: store)
    #expect(store.palette == nil && store.place == .aspiration(money.id))
    guard case .project(let chosen, editing: nil, _) = store.dialog else { return #expect(Bool(false), "New Project is open") }
    #expect(chosen.id == save.id)
}

@MainActor @Test func aNewGoalAsksForAnActiveLifeAspiration() async throws {
    let (store, _) = await openLife()
    ask("new goal", in: store)
    #expect(store.paletteCommands.map(\.title) == ["Health that lasts", "Money without worry"])
    store.palette?.text = "sail"
    #expect(store.paletteCommands.isEmpty && store.paletteProblem == "Nothing found")
    press(enter, in: store)
    #expect(store.palette != nil)
    store.palette?.text = "money"
    press(enter, in: store)
    guard case .goal(let chosen, editing: nil) = store.dialog else { return #expect(Bool(false), "New Goal is open") }
    #expect(chosen.id == money.id && store.place == .aspiration(money.id))
}

@MainActor @Test func anInteractionAsksForThePerson() async throws {
    let anika = Person(id: RecordID(), name: "Anika"), mum = Person(id: RecordID(), name: "Mum")
    let (store, _) = await openLife(people: [anika, mum])
    ask("log an", in: store)
    store.palette?.text = "mum"
    press(enter, in: store)
    #expect(store.place == .people && store.selectedPerson == mum.id && store.keyRequest == .newInteraction(mum.id))
}

@MainActor @Test(arguments: ["talk", "call", "met", "log a talk"])
func anInteractionIsFoundByEverydayWords(_ typed: String) async {
    let (store, _) = await openLife(people: [Person(id: RecordID(), name: "Anika")])
    store.perform(.palette, in: nil)
    store.palette?.text = typed
    #expect(store.highlighted?.title == "Log an interaction…")
}

@MainActor @Test func whatHasNothingToChooseFromIsNotThere() async {
    let (store, _) = await openLife()
    store.perform(.palette, in: nil)
    let titles = store.paletteCommands.map(\.title)
    #expect(titles.contains("New Goal…"))
    for title in ["New Project…", "Log an interaction…", "Move all in the Backlog…", "Move to a date…", "Set priority…"] {
        #expect(!titles.contains(title), "\(title)")
    }
}

@MainActor @Test func aDateShowsAsItWasReadBeforeReturn() async throws {
    let dentist = Action(title: try Title("Dentist"), doDate: thursday, priority: .p2)
    let (store, server) = await openLife([dentist])
    store.selection = dentist.id
    ask("postpone date", in: store)
    #expect(store.palette?.question != nil && store.paletteCommands.isEmpty && store.paletteProblem == nil)
    store.palette?.text = "fr"
    #expect(store.paletteCommands.isEmpty && store.paletteProblem == nil, "half a date is no mistake")
    press(enter, in: store)
    #expect(store.paletteProblem == "Not a date. Try 1 May." && store.palette != nil)
    store.palette?.text = "31 june"
    #expect(store.paletteProblem == nil)
    press(enter, in: store)
    #expect(store.paletteProblem == "June has no 31st.")
    store.palette?.text = "friday"
    #expect(store.highlighted?.title == "Friday, 29 January" && store.highlighted?.subject == "Dentist" && store.highlighted?.note == "0 planned")
    press(enter, in: store)
    for _ in 0..<2_000 where await server.actions.first?.doDate == thursday { try await Task.sleep(for: .milliseconds(1)) }
    #expect(await server.actions.first?.doDate == thursday.adding(1))
}

@MainActor @Test func goingToADateOffersBothYears() async {
    let (store, _) = await openLife()
    ask("calendar", in: store)
    store.palette?.text = "18 july"
    #expect(store.paletteCommands.map(\.title) == ["Saturday, 18 July 2026", "Sunday, 18 July 2027"])
    press(down, in: store)
    press(enter, in: store)
    #expect(store.place == .day(Day(iso: "2027-07-18")!) && store.palette == nil)
}

@MainActor @Test func thePriorityAndTheBacklogChange() async throws {
    let old = try (1...2).map { Action(title: try Title("Old \($0)"), doDate: thursday.adding(-$0), priority: .p2) }
    let (store, server) = await openLife(old)
    store.selection = old[0].id
    ask("urgent", in: store)
    #expect(store.paletteCommands.map(\.title) == ["Urgent", "Scheduled", "P1", "P3", "P4", "Quick", "Reminder"])
    store.palette?.text = "p1"
    press(enter, in: store)
    for _ in 0..<2_000 where await !server.actions.contains(where: { $0.priority == .p1 }) { try await Task.sleep(for: .milliseconds(1)) }
    #expect(await server.actions.first { $0.id == old[0].id }?.priority == .p1)
    ask("move all", in: store)
    store.palette?.text = "tomorrow"
    #expect(store.highlighted?.subject == "2 overdue")
    press(enter, in: store)
    for _ in 0..<2_000 where await server.actions.contains(where: { $0.doDate < thursday }) { try await Task.sleep(for: .milliseconds(1)) }
    #expect(await server.actions.map(\.doDate) == [thursday.adding(1), thursday.adding(1)])
}

@MainActor @Test func anActionGetsAProjectAndLosesItAgain() async throws {
    let run = goal("Run a 10K", health), save = goal("Six months of savings", money)
    func project(_ title: String, _ goal: Goal, _ status: Project.Status = .active) -> Project {
        Project(id: RecordID(), goal: goal.id, title: title, target: thursday.adding(60), status: status)
    }
    let base = project("Build a base", run), funds = project("Pick two funds", save)
    let shoes = Action(title: try Title("Buy shoes"), doDate: thursday, priority: .p2)
    let (store, server) = await openLife([shoes], goals: [save, run], projects: [funds, base, project("Race day", run, .planned)])
    func isLinked(to link: Action.Link) async -> Bool { await server.actions.first?.link == link }
    store.selection = shoes.id
    store.perform(.palette, in: nil)
    store.palette?.text = "project"
    #expect(store.paletteCommands.map(\.title) == ["New Project…", "Set project…", "Search for “project”"])
    ask("set project", in: store)
    #expect(store.palette?.question?.prompt == "Which Project?" && store.highlighted == nil)
    #expect(store.paletteCommands.map(\.title) == ["Build a base", "Pick two funds"], "it has none to take away")
    #expect(store.paletteCommands.map(\.subject) == ["Run a 10K", "Six months of savings"])
    store.palette?.text = "savings"
    press(enter, in: store)
    try await wait { await isLinked(to: .project(funds.id)) && store.canUndo }
    ask("set project", in: store)
    #expect(store.paletteCommands.map(\.title) == ["No project", "Build a base"])
    store.palette?.text = "no pro"
    press(enter, in: store)
    try await wait { await isLinked(to: .none) && store.canUndo }
    await store.undo()
    #expect(await isLinked(to: .project(funds.id)))
}

@MainActor @Test func theProjectOfWhatARoutineBroughtCannotBeSet() async throws {
    let run = goal("Run a 10K", health)
    let base = Project(id: RecordID(), goal: run.id, title: "Build a base", target: thursday.adding(60), status: .active)
    let morning = Routine(id: RecordID(), goal: run.id, title: "Morning run", status: .active, createdOn: thursday.adding(-30))
    let brought = Action(title: try Title("Morning run"), doDate: thursday, priority: .p2, link: .routine(morning.id))
    let shoes = Action(title: try Title("Buy shoes"), doDate: thursday, priority: .p2)
    let (store, _) = await openLife([brought, shoes], goals: [run], projects: [base], routines: [morning])
    func isOffered(for action: Action) -> Bool {
        store.selection = action.id
        store.perform(.palette, in: nil)
        defer { store.closePalette() }
        return store.paletteCommands.map(\.title).contains("Set project…")
    }
    #expect(isOffered(for: shoes) && !isOffered(for: brought))
}

@MainActor @Test func whatTheEndOfTheDayLeavesOpenMovesAtOnce() async throws {
    func due(_ days: Int) throws -> Action { Action(title: try Title("Due"), doDate: thursday.adding(days), priority: .p2) }
    let (store, server) = await openLife([try due(-1), try due(0), try due(0), try due(1)])
    let title = "Move all still open…"
    store.perform(.palette, in: nil)
    #expect(!store.paletteCommands.map(\.title).contains(title), "End of day is closed")
    store.closePalette()
    store.isEndOfDayOpen = true
    ask("move all", in: store)
    #expect(store.palette?.question?.prompt == "Which date? Such as Friday or 1 May")
    store.palette?.text = "tomorrow"
    #expect(store.highlighted?.subject == "3 still open" && store.highlighted?.note == "1 planned")
    press(enter, in: store)
    try await wait { await server.actions.allSatisfy { $0.doDate == thursday.adding(1) } }
    #expect(store.isEndOfDayOpen)
    store.perform(.palette, in: nil)
    #expect(!store.paletteCommands.map(\.title).contains(title), "nothing is left open")
}

/// The panel is over the list, so only what moved all of them can be taken back there.
@MainActor @Test(arguments: [("still open", 0), ("backlog", -1)])
func oneThatMovesFromEndOfDayCanBeTakenBackThere(_ command: String, _ days: Int) async throws {
    let day = thursday.adding(days)
    let (store, server) = await openLife([Action(title: try Title("Dentist"), doDate: day, priority: .p2)])
    store.isEndOfDayOpen = true
    ask(command, in: store)
    store.palette?.text = "tomorrow"
    press(enter, in: store)
    try await wait { store.canUndo && store.notice?.text == "Moved 1 to tomorrow" }
    await store.undo()
    #expect(await server.actions.map(\.doDate) == [day])
}

@MainActor @Test func aPastDayMovesOnlyWhatItLeftOpen() async throws {
    let yesterday = thursday.adding(-1)
    let (store, server) = await openLife(try [-2, -1, 0].map { Action(title: try Title("Due"), doDate: thursday.adding($0), priority: .p2) })
    store.go(.day(yesterday))
    await store.opening?.value
    store.isEndOfDayOpen = true
    ask("still open", in: store)
    store.palette?.text = "tomorrow"
    #expect(store.highlighted?.subject == "1 still open")
    press(enter, in: store)
    try await wait { await server.actions.map(\.doDate) == [thursday.adding(-2), thursday.adding(1), thursday] }
}

@MainActor @Test func escapeGoesBackToTheCommandsAndThenOut() async throws {
    let dentist = Action(title: try Title("Dentist"), doDate: thursday, priority: .p2)
    let (store, server) = await openLife([dentist])
    store.selection = dentist.id
    ask("move to a date", in: store)
    store.palette?.text = "friday"
    press(escape, in: store)
    #expect(store.palette != nil && store.palette?.question == nil && store.palette?.text == "")
    #expect(store.paletteCommands.first?.title == "Complete")
    press(escape, in: store)
    #expect(store.palette == nil)
    #expect(await server.actions == [dentist])
}

@MainActor @Test func anAnswerThatSavesWaitsForTheServer() async throws {
    let dentist = Action(title: try Title("Dentist"), doDate: thursday, priority: .p2)
    let (store, server) = await openLife([dentist])
    store.selection = dentist.id
    ask("move to a date", in: store)
    await server.set(isAway: true)
    for _ in 1...3 { await store.tick() }
    store.palette?.text = "friday"
    #expect(store.highlighted.map(store.canRun) == false)
    press(enter, in: store)
    #expect(store.palette != nil)
}

@MainActor @Test func theArrowsDoNothingWithoutRows() async {
    let (store, _) = await openLife()
    ask("go to a date", in: store)
    press(down, in: store)
    press(up, in: store)
    #expect(store.palette?.question != nil && store.highlighted == nil)
}

// MARK: Going to a record by its name

@MainActor @Test func goalsAndOpenActionsComeAfterEveryCommand() async throws {
    let party = goal("Plan a street party", health)
    let call = Action(title: try Title("Plan the call with Priya"), doDate: thursday.adding(2), priority: .p2)
    let done = Action(title: try Title("Plan the week"), doDate: thursday, priority: .p2, completedOn: thursday)
    let (store, _) = await openLife([call, done], goals: [party])
    func rows(_ typed: String) -> [String] {
        store.perform(.palette, in: nil)
        defer { store.closePalette() }
        store.palette?.text = typed
        return store.paletteCommands.map(\.title)
    }
    #expect(rows("plan") == ["New DuoCycle", "Plan a street party", "Plan the call with Priya", "Search for “plan”"])
    #expect(rows("street party") == ["Plan a street party", "Search for “street party”"])
    #expect(rows("priya") == ["Plan the call with Priya", "Search for “priya”"])
    #expect(!rows("").contains("Plan a street party"), "only once something is typed")
    store.perform(.palette, in: nil)
    store.palette?.text = "plan"
    #expect(store.highlighted?.title == "New DuoCycle")
    #expect(store.paletteCommands.map(\.subject) == ["", "Health that lasts", "", ""])
    #expect(store.paletteCommands.map(\.note) == ["", "Goal, active", "Action, 30 Jan", ""])
}

@MainActor @Test func aChosenActionIsSelectedOnItsDayAndHasItsCommandsNext() async throws {
    let call = Action(title: try Title("Call Priya"), doDate: thursday.adding(2), priority: .p2)
    let (store, server) = await openLife([call])
    store.go(.topics)
    ask("priya", in: store)
    #expect(store.palette == nil && store.place == .day(thursday.adding(2)) && store.selection == call.id)
    await store.opening?.value
    #expect(await server.actions == [call], "going there changes nothing")
    ask("done", in: store)
    try await wait { await server.actions.first?.isDone == true }
}

@MainActor @Test func aChosenGoalIsSelectedAndHasItsCommandsNext() async throws {
    let party = goal("Plan a street party", health), run = goal("Run a 10K", health)
    let (store, server) = await openLife(goals: [run, party])
    func status(of goal: Goal) async -> Goal.Status? { await server.alignment.goal(goal.id)?.status }
    ask("street party", in: store)
    #expect(store.place == .aspiration(health.id) && store.node == .goal(party.id))
    await store.opening?.value
    #expect(await status(of: party) == .active, "going there changes nothing")
    store.perform(.palette, in: nil)
    let commands = store.paletteCommands.filter { $0.group == .selection }
    #expect(commands.map(\.title) == ["Complete", "Drop"] && Set(commands.map(\.subject)) == ["Plan a street party"])
    ask("drop", in: store)
    try await wait { await status(of: party) == .dropped && store.canUndo }
    #expect(await status(of: run) == .active)
    await store.undo()
    #expect(await status(of: party) == .active)
    ask("done", in: store)
    try await wait { await status(of: party) == .completed }
    store.go(.aspiration(money.id))
    store.perform(.palette, in: nil)
    #expect(!store.paletteCommands.contains { $0.group == .selection }, "no Goal was chosen there")
}

// MARK: Backups

private func backup(_ day: String, _ time: String, _ reason: String) -> Backup {
    Backup(id: "\(day)-\(reason)", day: Day(iso: day)!, time: TimeOfDay(written: time)!, reason: reason)
}
private let kept = [
    backup("2027-01-28", "9:12", "daily"), backup("2027-01-27", "18:40", "before-restore"), backup("2027-01-22", "8:05", "manual"),
    backup("2026-12-25", "9:00", "before-1.7.0"),
]
/// Waits for what a command does after the palette has closed, or while it looks something up.
@MainActor private func wait(for condition: () async -> Bool) async throws {
    for _ in 0..<2_000 where await !condition() { try await Task.sleep(for: .milliseconds(1)) }
    #expect(await condition())
}

@MainActor @Test func onlyALifeOSWithBackupsHasTheirCommands() async {
    let titles = ["Back up now", "Restore a backup…"]
    func offered(_ backups: FakeBackups?) async -> [String] {
        await openPalette(backups: backups).store.paletteCommands.map(\.title).filter(titles.contains)
    }
    #expect(await offered(FakeBackups()) == titles)
    #expect(await offered(FakeBackups(isThere: false)).isEmpty)
    #expect(await offered(nil).isEmpty)
}

@MainActor @Test(arguments: [
    ("back", "Back up now"), ("save", "Back up now"), ("export", "Back up now"), ("bun", "Back up now"),
    ("restore", "Restore a backup…"), ("recover", "Restore a backup…"), ("go back", "Restore a backup…"), ("go", "Go to today"),
])
func theBackupCommandsAreFoundByOtherWordsToo(_ typed: String, _ title: String) async {
    let (store, _) = await openPalette(typing: typed, backups: FakeBackups())
    #expect(store.highlighted?.title == title)
}

@MainActor @Test func goingBackComesAfterEveryOtherMatch() async throws {
    let dropped = Action(title: try Title("Dentist"), doDate: thursday, priority: .p2, droppedOn: thursday)
    let late = Action(title: try Title("Old"), doDate: thursday.adding(-1), priority: .p2)
    let (store, _) = await openPalette(actions: [dropped, late], backups: FakeBackups())
    store.closePalette()
    store.selection = dropped.id
    store.perform(.palette, in: nil)
    store.palette?.text = "back"
    #expect(store.paletteCommands.map(\.title) == ["Back up now", "Move all in the Backlog…", "Restore a backup…", "Search for “back”"])
    store.palette?.text = "restore"
    #expect(store.paletteCommands.map(\.title) == ["Restore", "Restore a backup…", "Search for “restore”"])
}

@MainActor @Test func aBackupIsMadeAlsoWhileTheServerIsAway() async throws {
    let (store, server) = await openPalette(backups: FakeBackups())
    await server.set(isAway: true)
    for _ in 1...3 { await store.tick() }
    store.go(.topics)
    ask("back up", in: store)
    #expect(store.palette == nil)
    try await wait { store.backupState == .init(text: "Backed up at 09:12", isProblem: false) }
    #expect(store.place == .topics)
}

@MainActor @Test func aBackupThatFailsSaysWhy() async throws {
    let backups = FakeBackups()
    await backups.fail("Docker is not running.")
    let (store, _) = await openPalette(backups: backups)
    ask("back up", in: store)
    try await wait { store.backupState == .init(text: "Not backed up. Docker is not running.", isProblem: true) }
}

@MainActor @Test func theBackupsAreLookedUpOnlyOnceTheyAreAskedFor() async throws {
    let backups = FakeBackups(kept)
    let (store, _) = await openPalette(typing: "restore a", backups: backups)
    #expect(await backups.looks == 0)
    press(enter, in: store)
    #expect(store.palette?.question?.prompt == "Which backup?" && store.paletteProblem == nil)
    press(down, in: store)
    try await wait { !store.paletteCommands.isEmpty }
    #expect(await backups.looks == 1)
    #expect(store.paletteCommands.map(\.title) == ["Thu 28 Jan, 09:12", "Wed 27 Jan, 18:40", "Fri 22 Jan, 08:05", "Fri 25 Dec 2026, 09:00"])
    #expect(store.paletteCommands.map(\.note) == ["daily", "before a restore", "manual", "before 1.7.0"])
    #expect(store.highlighted == nil, "Return does nothing yet")
}

@MainActor @Test(arguments: [
    ("fri", ["Fri 22 Jan, 08:05", "Fri 25 Dec 2026, 09:00"]), ("friday 22", ["Fri 22 Jan, 08:05"]), ("yesterday", ["Wed 27 Jan, 18:40"]),
    ("daily", ["Thu 28 Jan, 09:12"]), ("december", ["Fri 25 Dec 2026, 09:00"]), ("1.7", ["Fri 25 Dec 2026, 09:00"]), ("mon", []),
])
func typingLeavesTheBackupsThatFit(_ typed: String, _ titles: [String]) async throws {
    let (store, _) = await openPalette(backups: FakeBackups(kept))
    ask("restore", in: store)
    try await wait { !store.paletteCommands.isEmpty }
    store.palette?.text = typed
    #expect(store.paletteCommands.map(\.title) == titles)
    #expect(store.paletteProblem == (titles.isEmpty ? "Nothing found" : nil))
}

@MainActor @Test func aChosenBackupIsAskedForAndCancelSaysNothing() async throws {
    let backups = FakeBackups(kept)
    let (store, server) = await openPalette(backups: backups)
    await server.set(isAway: true)
    for _ in 1...3 { await store.tick() }
    ask("restore", in: store)
    try await wait { !store.paletteCommands.isEmpty }
    press(down, in: store)
    press(down, in: store)
    press(enter, in: store)
    #expect(store.palette == nil && store.dialog == nil, "the app has no question of its own")
    try await wait { await !backups.asked.isEmpty }
    #expect(await backups.asked == [kept[1].id])
    #expect(store.backupState == nil)
}

@MainActor @Test func aListThatCannotBeReadSaysWhyAndEscapeGoesBack() async throws {
    let backups = FakeBackups(kept)
    await backups.fail("LifeOS cannot reach its backups.")
    let (store, _) = await openPalette(backups: backups)
    ask("restore", in: store)
    try await wait { store.paletteProblem == "LifeOS cannot reach its backups." }
    press(enter, in: store)
    press(escape, in: store)
    #expect(store.palette != nil && store.palette?.question == nil && store.paletteProblem == nil)
    let none = await openPalette(backups: FakeBackups()).store
    ask("restore", in: none)
    try await wait { none.paletteProblem == "No backups yet" }
}

@MainActor @Test func aLateListDoesNotShowInAnotherPalette() async throws {
    let backups = FakeBackups(kept)
    let (store, _) = await openPalette(backups: backups)
    ask("restore", in: store)
    press(escape, in: store)
    try await wait { await backups.looks == 1 }
    try await Task.sleep(for: .milliseconds(20))
    #expect(store.palette?.question == nil && store.palette?.lookedUp == nil)
}
