import LifeOSDomain
import Testing

@testable import LifeOSUI

private let thursday = Day(iso: "2027-01-28")!

@MainActor private final class FakeCenter: ReminderCenter {
    var allows = true, asked = 0
    var times: [[String]] = []
    func isAllowed() async -> Bool {
        asked += 1
        return allows
    }
    func replace(with reminders: [Reminder]) async { times.append(reminders.map(\.time.text)) }
}
@MainActor private func remindingStore(isOn: Bool, _ center: FakeCenter, saved: @escaping (Bool) -> Void = { _ in }) async throws -> (AppStore, Action) {
    let call = Action(title: try Title("Call the bank"), doDate: thursday, priority: .p2, time: TimeOfDay(written: "12:00"))
    let reminding = Reminding(center: center, isOn: isOn, save: saved) { TimeOfDay(written: "8:00")! }
    let store = AppStore(repository: FakeServer(today: thursday, actions: [call]), reminding: reminding) { thursday }
    await store.load()
    return (store, call)
}
@MainActor private func settled(_ store: AppStore, _ center: FakeCenter) async -> [String]? {
    await store.reminders()
    return center.times.last
}

@MainActor @Test func macOSIsAskedOnlyOnceRemindersAreTurnedOn() async throws {
    let center = FakeCenter()
    var saved: [Bool] = []
    let (store, _) = try await remindingStore(isOn: false, center) { saved.append($0) }
    await store.reminders()
    #expect(center.asked == 0 && center.times.isEmpty && store.canRemind && !store.isReminding)
    await store.setReminding(true)
    #expect(center.asked == 1 && center.times == [["12:00"]] && saved == [true])
    await store.setReminding(false)
    #expect(center.times.last == [] && saved == [true, false])
}

@MainActor @Test func aReminderFollowsItsAction() async throws {
    let center = FakeCenter()
    let (store, call) = try await remindingStore(isOn: true, center)
    #expect(await settled(store, center) == ["12:00"])
    _ = await store.apply(.setTime(TimeOfDay(written: "15:30")), to: call.id)
    #expect(await settled(store, center) == ["15:30"])
    _ = await store.apply(.complete(on: thursday), to: call.id)
    #expect(await settled(store, center) == [])
}

@MainActor @Test func theAppSaysThatMacOSHoldsRemindersBack() async throws {
    let center = FakeCenter()
    center.allows = false
    let (store, _) = try await remindingStore(isOn: false, center)
    await store.setReminding(true)
    #expect(store.isReminding && store.isReminderBlocked)
    #expect(store.notice?.text.contains("System Settings") == true)
}

@MainActor @Test func anAppThatMayNotRemindOffersNothing() async throws {
    let store = AppStore(repository: FakeServer(today: thursday)) { thursday }
    await store.load()
    await store.setReminding(true)
    #expect(!store.canRemind && !store.isReminding)
}
