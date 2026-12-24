import LifeOSDomain
import Testing

private let call = Action(
    title: try! Title("Call Mum"), doDate: Day(iso: "2027-01-28")!, priority: .p2, time: TimeOfDay(hour: 9, minute: 0))

@Test func aDraftAsksForWhatIsTypedAndDiffers() throws {
    #expect(ActionDraft().changes(to: call) == [])
    #expect(
        ActionDraft([.title: " Call Dad ", .time: "3:30 pm"]).changes(to: call)
            == [.rename(try Title("Call Dad")), .setTime(TimeOfDay(hour: 15, minute: 30))])
    #expect(ActionDraft([.title: "Call Mum ", .time: "9:00"]).changes(to: call) == [])
    #expect(ActionDraft([.time: " "]).changes(to: call) == [.setTime(nil)])
}

@Test func aDraftKeepsOnlyTextThatIsNotSaved() {
    let tooLong = String(repeating: "a", count: Title.maxCharacters + 1)
    let unsavable = ActionDraft([.title: tooLong, .time: "half three"])
    #expect(unsavable.changes(to: call) == [])
    #expect(unsavable.unsaved(in: call) == unsavable)
    #expect(ActionDraft([.title: "Call Mum ", .time: "9:00"]).unsaved(in: call) == nil)
    #expect(ActionDraft([.title: "Call Dad", .time: "9:00"]).unsaved(in: call) == ActionDraft([.title: "Call Dad"]))
    // The title was cleared, and nothing typed in its place.
    #expect(ActionDraft([.title: " "]).unsaved(in: call) == nil)
}

@Test func aNoteIsSavedTrimmedAndAnEmptyOneClearsIt() {
    var details = Action.Details()
    details.note = "Ask about March"
    let noted = Action(title: call.title, doDate: call.doDate, priority: .p2, details: details)
    #expect(ActionDraft([.note: "\n- March\n- her knee \n"]).changes(to: noted) == [.setNote("- March\n- her knee")])
    #expect(ActionDraft([.note: " Ask about March\n"]).unsaved(in: noted) == nil)
    #expect(ActionDraft([.note: " "]).changes(to: noted) == [.setNote("")])
    #expect(ActionChange.setNote("").undone(for: noted) == [.setNote("Ask about March")])
    #expect(noted.moved(to: noted.doDate.adding(1), today: noted.doDate).note == "Ask about March")
}
