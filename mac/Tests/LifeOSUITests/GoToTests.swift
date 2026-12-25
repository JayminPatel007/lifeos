import LifeOSDomain
import Testing

@testable import LifeOSUI

private let thursday = Day(iso: "2027-01-28")!

@MainActor @Test func weekComesBackToWhereItWasLeft() {
    let store = AppStore(repository: FakeServer(today: thursday)) { thursday }
    store.openWeek()
    #expect(store.place == .week(thursday.monday))
    let july = Day(iso: "2026-07-13")!
    store.goTo(Day(iso: "2026-07-18")!)
    #expect(store.place == .week(july), "the week of the day")
    for zone in [AppStore.Zone.focus, .knowledge] {
        store.open(zone)
        store.openWeek()
        #expect(store.place == .week(july))
    }
    store.openWeek()
    #expect(store.place == .week(thursday.monday), "a second press goes to this week")
    store.open(july.adding(-7))
    store.openWeek()
    #expect(store.place == .week(july.adding(-7)), "the week of the open day")
}

@MainActor @Test func aNewDayStartsAtItsOwnWeek() async {
    var now = thursday
    let store = AppStore(repository: FakeServer(today: thursday)) { now }
    store.go(.week(Day(iso: "2026-07-13")!))
    store.go(.day(thursday))
    now = thursday.adding(1)
    await store.tick()
    store.openWeek()
    #expect(store.place == .week(thursday.monday))
}

@MainActor @Test func goToOpensADayFromDay() {
    let store = AppStore(repository: FakeServer(today: thursday)) { thursday }
    store.show(.goTo, under: .zero)
    store.goTo(Day(iso: "2026-07-18")!)
    #expect(store.place == .day(Day(iso: "2026-07-18")!))
    #expect(store.panels.isEmpty)
}

@MainActor @Test func aLookAtThePrinciplesFromDayLeavesTheAlignmentZoneWhereItWas() {
    let store = AppStore(repository: FakeServer(today: thursday)) { thursday }
    store.go(.principles(isFromDay: true))
    store.open(.focus)
    store.open(.alignment)
    #expect(store.place == .overview)

    store.go(.principles())
    store.open(.focus)
    store.open(.alignment)
    #expect(store.place == .principles())
}
