import LifeOSDomain
import Testing

@testable import LifeOSUI

private let thursday = Day(iso: "2027-01-28")!

@MainActor private func open(_ server: FakeServer) async -> AppStore {
    let store = AppStore(repository: server) { thursday }
    await store.load()
    return store
}
private func action(_ title: String, _ priority: Priority = .p2, on day: Day = thursday, link: Action.Link = .none) throws -> Action {
    Action(title: try Title(title), doDate: day, priority: priority, link: link)
}

/// Three starred Actions of today, and one that is not.
private struct Four {
    let all: [Action], entry: DailyEntry
    init() throws {
        all = try [action("A", .p1), action("B"), action("C", .p3), action("D", .p4)]
        entry = DailyEntry(date: thursday, success: all.prefix(3).map(\.id), reflection: "", version: 1)
    }
    func server() -> FakeServer { FakeServer(today: thursday, actions: all, entries: [entry]) }
}

@MainActor @Test func severalActionsMoveAndOneUndoBringsAllBackWithTheirStars() async throws {
    let four = try Four(), server = four.server(), store = await open(server)
    store.click(four.all[1].id, [])
    store.click(four.all[0].id, [])
    store.click(four.all[2].id, .command)
    store.click(four.all[3].id, .shift)
    #expect(store.severalSelected.map(\.title.text) == ["A", "C", "D"])
    await store.changeTogether(store.severalSelected.map(\.id), .move(to: thursday.adding(1)))
    #expect(store.notice?.text == "Moved 3 to tomorrow")
    #expect(await server.actions.filter { $0.doDate == thursday }.map(\.title.text) == ["B"])
    #expect(await server.entries[thursday]?.success == [four.all[1].id])
    #expect(store.selection == four.all[1].id, "the list keeps the keyboard")
    await store.undo()
    #expect(await server.actions == four.all)
    #expect(await server.entries[thursday]?.success == four.entry.success)
    #expect(store.severalSelected.map(\.title.text) == ["A", "C", "D"])
    #expect(!store.canUndo)
}

@MainActor @Test func severalActionsAreCompletedOrDroppedTogether() async throws {
    let four = try Four(), server = four.server(), store = await open(server)
    store.select(four.all[0].id)
    store.extendSelection(to: four.all[1].id)
    await store.completeSelected()
    #expect(store.notice?.text == "2 done")
    #expect(await server.actions.filter(\.isDone).count == 2)
    #expect(await server.entries[thursday]?.success == four.entry.success, "a done one keeps its star")
    await store.undo()
    #expect(await server.actions == four.all)
    await store.dropSelected()
    #expect(store.notice?.text == "Dropped 2")
    #expect(await server.actions.filter(\.isDropped).count == 2)
    await store.undo()
    #expect(await server.actions == four.all)
    #expect(await server.entries[thursday]?.success == four.entry.success)
}

@MainActor @Test func severalOfAComingDayAreDoneToday() async throws {
    let friday = thursday.adding(1)
    let actions = try [action("A", on: friday), action("B", on: friday)]
    let server = FakeServer(today: thursday, actions: actions), store = await open(server)
    store.open(friday)
    await store.load()
    await store.changeTogether(actions.map(\.id), .complete(on: thursday))
    #expect(store.notice?.text == "2 done today. They are in today’s list.")
    #expect(await server.actions.allSatisfy { $0.completedOn == thursday })
}

/// What the Routine has on that day already does not stop the others.
@MainActor @Test func whatCannotGoStaysSelectedAndSaysWhy() async throws {
    let run = Routine(id: RecordID(), goal: RecordID(), title: "Easy run", status: .active, createdOn: thursday)
    let (missed, today) = (try action("Run", on: thursday.adding(-1), link: .routine(run.id)), try action("Run", link: .routine(run.id)))
    let late = try action("Late", on: thursday.adding(-2))
    let server = FakeServer(
        today: thursday, alignment: Alignment(aspirations: [], goals: [], projects: [], routines: [run]),
        actions: [missed, today, late])
    let store = await open(server)
    await store.changeTogether([missed.id, late.id], .move(to: thursday))
    #expect(store.notice?.text == "Moved 1 to today")
    #expect(store.failure?.message == "1 stays, because its Routine has an Action that day.")
    #expect(store.selection == missed.id)
    #expect(await server.actions.first { $0.id == late.id }?.doDate == thursday)
    #expect(await server.actions.first { $0.id == missed.id }?.doDate == thursday.adding(-1))
}

@MainActor @Test func aRefusedChangeOfSeveralChangesNothing() async throws {
    let four = try Four(), server = four.server(), store = await open(server)
    await server.set(isAway: true)
    store.select(four.all[0].id)
    store.extendSelection(to: four.all[1].id)
    await store.dropSelected()
    #expect(store.failure != nil)
    #expect(!store.canUndo)
    #expect(store.severalSelected.count == 2)
    #expect(await server.actions == four.all)
}

/// ⌘Z there takes back what the panel moved, and nothing that was done before in the list behind it.
@MainActor @Test func theEndOfDayPanelTakesBackWhatItMoved() async throws {
    let four = try Four(), server = four.server(), store = await open(server)
    await store.changeTogether([four.all[3].id], .drop(on: thursday))
    store.isEndOfDayOpen = true
    #expect(!store.canUndo)
    await store.changeTogether(four.all.prefix(3).map(\.id), .move(to: thursday.adding(1)))
    #expect(store.notice?.text == "Moved 3 to tomorrow")
    await store.undo()
    #expect(await server.actions.filter(\.isOpen) == Array(four.all.prefix(3)))
    #expect(store.selection == nil, "nothing in the list behind it")
    #expect(await server.entries[thursday]?.success == four.entry.success)
    #expect(!store.canUndo)
}

/// The stars that leave change the entry of the day, which has text that is not saved yet.
@MainActor @Test func whatIsTypedInDayOutlivesAChangeOfSeveral() async throws {
    let four = try Four(), server = four.server(), store = await open(server)
    store.reflection = "A good day"
    await store.changeTogether(four.all.map(\.id), .move(to: thursday.adding(1)))
    await store.undo()
    await store.saveText(on: [.day(thursday)]).value
    #expect(store.conflict == nil)
    #expect(await server.entries[thursday]?.reflection == "A good day")
    #expect(await server.entries[thursday]?.success == four.entry.success)
}
