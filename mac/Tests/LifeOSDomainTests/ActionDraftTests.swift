import LifeOSDomain
import Testing

private let today = Day(iso: "2027-01-28")!
private let call = Action(
    title: try! Title("Call Mum"), doDate: Day(iso: "2027-01-28")!, priority: .p2, time: TimeOfDay(hour: 9, minute: 0))

@Test func aDraftAsksForWhatIsTypedAndDiffers() throws {
    #expect(ActionDraft().changes(to: call, today: today) == [])
    #expect(
        ActionDraft([.title: " Call Dad ", .time: "3:30 pm"]).changes(to: call, today: today)
            == [.rename(try Title("Call Dad")), .setTime(TimeOfDay(hour: 15, minute: 30))])
    #expect(ActionDraft([.title: "Call Mum ", .time: "9:00"]).changes(to: call, today: today) == [])
    #expect(ActionDraft([.time: " "]).changes(to: call, today: today) == [.setTime(nil)])
}

@Test func aDraftKeepsOnlyTextThatIsNotSaved() {
    let tooLong = String(repeating: "a", count: Title.maxCharacters + 1)
    let unsavable = ActionDraft([.title: tooLong, .time: "half three"])
    #expect(unsavable.changes(to: call, today: today) == [])
    #expect(unsavable.unsaved(in: call, today: today) == unsavable)
    #expect(ActionDraft([.title: "Call Mum ", .time: "9:00"]).unsaved(in: call, today: today) == nil)
    #expect(ActionDraft([.title: "Call Dad", .time: "9:00"]).unsaved(in: call, today: today) == ActionDraft([.title: "Call Dad"]))
    // The title was cleared, and nothing typed in its place.
    #expect(ActionDraft([.title: " "]).unsaved(in: call, today: today) == nil)
}

@Test func aNoteIsSavedTrimmedAndAnEmptyOneClearsIt() {
    var details = Action.Details()
    details.note = "Ask about March"
    let noted = Action(title: call.title, doDate: call.doDate, priority: .p2, details: details)
    #expect(ActionDraft([.note: "\n- March\n- her knee \n"]).changes(to: noted, today: today) == [.setNote("- March\n- her knee")])
    #expect(ActionDraft([.note: " Ask about March\n"]).unsaved(in: noted, today: today) == nil)
    #expect(ActionDraft([.note: " "]).changes(to: noted, today: today) == [.setNote("")])
    #expect(ActionChange.setNote("").undone(for: noted) == [.setNote("Ask about March")])
    #expect(noted.moved(to: noted.doDate.adding(1), today: noted.doDate).note == "Ask about March")
}

@Test func aDeadlineIsReadAsADateAndReadAgainAsTheSameDay() {
    var details = Action.Details()
    details.deadline = Day(iso: "2027-01-05")
    let missed = Action(title: call.title, doDate: call.doDate, priority: .p2, details: details)
    #expect(ActionDraft([.deadline: "next friday"]).changes(to: call, today: today) == [.setDeadline(Day(iso: "2027-02-05"))])
    // A past day without its year would be read as the next one.
    let shown = ActionDraft.Field.deadline.text(of: missed)
    #expect(shown == "5 Jan 2027" && ActionDraft([.deadline: shown]).unsaved(in: missed, today: today) == nil)
    #expect(ActionDraft([.deadline: " "]).changes(to: missed, today: today) == [.setDeadline(nil)])
    let unreal = ActionDraft([.deadline: "30 Feb"])
    #expect(unreal.unsaved(in: call, today: today) == unreal)
    #expect(ActionDraft.problem(with: "30 Feb", in: .deadline, today: today) == "February has no 30th.")
}
