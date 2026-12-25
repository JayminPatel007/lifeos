import Testing

@testable import LifeOSDomain

private let thursday = Day(iso: "2027-01-28")!

private func action(
    _ title: String, _ day: Day, _ time: String?, done: Day? = nil, dropped: Day? = nil, waiting: Day? = nil
) throws -> Action {
    var details = Action.Details()
    details.waitingSince = waiting
    return Action(
        title: try Title(title), doDate: day, priority: .p2, completedOn: done, droppedOn: dropped,
        time: time.flatMap(TimeOfDay.init(written:)), details: details)
}
private func reminded(_ actions: [Action], at now: String, atMost limit: Int = 60) -> [String] {
    Reminder.all(for: actions, today: thursday, now: TimeOfDay(written: now)!, atMost: limit).map(\.title.text)
}

@Test func whatIsStillToComeIsRemindedOfSoonestFirst() throws {
    let actions = [
        try action("tomorrow early", thursday.adding(1), "8:00"), try action("noon", thursday, "12:00"),
        try action("morning", thursday, "9:00"), try action("yesterday", thursday.adding(-1), "18:00"),
        try action("no time", thursday, nil),
    ]
    #expect(reminded(actions, at: "11:59") == ["noon", "tomorrow early"])
    // Its minute has begun, so it was reminded of.
    #expect(reminded(actions, at: "12:00") == ["tomorrow early"])
    #expect(reminded(actions, at: "0:00", atMost: 2) == ["morning", "noon"])
}
@Test func onlyWhatYouHaveToDoIsRemindedOf() throws {
    let actions = [
        try action("done", thursday, "12:00", done: thursday), try action("dropped", thursday, "12:00", dropped: thursday),
        try action("waits", thursday, "12:00", waiting: thursday), try action("open", thursday, "12:00"),
    ]
    #expect(reminded(actions, at: "8:00") == ["open"])
}
