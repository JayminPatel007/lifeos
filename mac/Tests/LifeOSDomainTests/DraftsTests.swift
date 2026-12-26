import Testing

@testable import LifeOSDomain

private let monday = Day(iso: "2027-01-25")!
private let life = LifeData(
    today: monday, alignment: Alignment(aspirations: [], goals: [], projects: [], routines: []), actions: [])
private func review(_ notes: String = "", version: Int64 = 1, done: Set<ReviewStep> = [], isComplete: Bool = false) -> WeeklyReview {
    WeeklyReview(week: monday, done: done, notes: notes, isComplete: isComplete, version: version)
}
private func typing(_ notes: String, over stored: WeeklyReview) -> Drafts<WeeklyReview> {
    var drafts = Drafts<WeeklyReview>()
    drafts.type(review(notes, version: stored.version, done: stored.done), over: stored)
    return drafts
}

@Test func typedTextWaitsForEachRecordUntilItIsSaved() {
    var drafts = typing("Mornings work.", over: review())
    let next = WeeklyReview(week: monday.adding(7))
    #expect(drafts.current(next) == next)
    #expect(drafts.current(review()).notes == "Mornings work.")
    #expect(drafts.unsavedKeys == [monday])
    drafts.didSave(drafts.unsaved(monday)!, as: review("Mornings work.", version: 2))
    #expect(drafts.unsavedKeys.isEmpty)
    #expect(drafts.current(review("Mornings work.", version: 2)).version == 2)
}

@Test func typingTheStoredTextAgainLeavesNothingToSave() {
    var drafts = typing("Mornings", over: review("Morning"))
    drafts.type(review("Morning"), over: review("Morning"))
    #expect(drafts == Drafts())
}

@Test func spacesAtTheEndCanBeTypedButAreNotSaved() {
    var drafts = typing("Mornings ", over: review("Mornings"))
    #expect(drafts.current(review("Mornings")).notes == "Mornings ")
    #expect(drafts.unsaved(monday) == nil)
    drafts.type(review("Mornings work. "), over: review("Mornings"))
    #expect(drafts.unsaved(monday)?.notes == "Mornings work.")
}

@Test func whatIsTypedDuringASaveIsSavedNext() {
    var drafts = typing("Mornings", over: review())
    let saved = drafts.unsaved(monday)!
    drafts.type(review("Mornings work."), over: review())
    // Before the screen loads again.
    drafts.didSave(saved, as: review("Mornings", version: 2))
    #expect(drafts.unsaved(monday) == review("Mornings work.", version: 2))
}

@Test func whatIsTypedRightAfterASaveGoesOverTheSavedRecord() {
    var week = WeekSnapshot(
        life: life, monday: monday, review: review(),
        days: Array(repeating: .init(), count: 7), trackers: [])
    var drafts = typing("Mornings", over: week.review)
    let saved = drafts.unsaved(monday)!, stored = review("Mornings", version: 2)
    drafts.didSave(saved, as: stored)
    week.didStore(stored)
    // Before the screen loads again.
    #expect(drafts.current(week.review).notes == "Mornings")
    drafts.type(review("Mornings work.", version: week.review.version), over: week.review)
    drafts.refresh(stored)
    #expect(drafts.unsaved(monday) == review("Mornings work.", version: 2))
}

@Test func aChangeBySomeoneElseAfterASaveIsStillRefused() {
    var drafts = typing("Mornings", over: review())
    let saved = drafts.unsaved(monday)!
    drafts.type(review("Mornings work."), over: review())
    drafts.didSave(saved, as: review("Mornings", version: 2))
    drafts.refresh(review("Theirs.", version: 3))
    #expect(drafts.unsaved(monday)?.version == 2)
}

@Test func aSnapshotTakesOnlyItsOwnNewerRecord() {
    var day = DaySnapshot(life: life, day: monday, entry: DailyEntry(date: monday, reflection: "Slow.", version: 2))
    day.didStore(DailyEntry(date: monday.adding(1), reflection: "Another day.", version: 9))
    day.didStore(DailyEntry(date: monday, reflection: "Late.", version: 1))
    #expect(day.entry.reflection == "Slow.")
    day.didStore(DailyEntry(date: monday, reflection: "Slow start.", version: 3))
    #expect(day.entry.reflection == "Slow start.")
}

@Test func aNewerRecordKeepsWhatIsTyped() {
    var drafts = typing("Mornings work.", over: review())
    drafts.refresh(review(version: 2, done: [.priorities]))
    #expect(drafts.unsaved(monday) == review("Mornings work.", version: 2, done: [.priorities]))
}

@Test func typedTextNeverReplacesWhatSomeoneElseWrote() {
    let theirs = review("Theirs.", version: 2)
    var drafts = typing("Mine.", over: review())
    drafts.refresh(theirs)
    #expect(drafts.unsaved(monday)?.version == 1)
    drafts.accept(theirs)
    #expect(drafts.current(theirs) == theirs)
}

@Test func takingTheirsKeepsTextThatDoesNotConflict() {
    var drafts = typing("Mornings work.", over: review())
    drafts.accept(review(version: 2, done: [.priorities]))
    #expect(drafts.unsaved(monday)?.notes == "Mornings work.")
}

@Test func aReviewCompletedElsewhereDoesNotSwallowTypedText() {
    var drafts = typing("Mornings work.", over: review())
    drafts.refresh(review(version: 2, isComplete: true))
    #expect(drafts.unsaved(monday) == review("Mornings work.", version: 1))
}

@Test func anAnnualReviewKeepsAllThreeTexts() {
    let stored = AnnualReview(year: 2027, highlights: "Kitchen", version: 3)
    var typed = stored
    (typed.lessons, typed.nextFocus) = ("Rest is work.", "Swim")
    var drafts = Drafts<AnnualReview>()
    drafts.type(typed, over: stored)
    #expect(drafts.unsaved(2027) == AnnualReview(year: 2027, highlights: "Kitchen", lessons: "Rest is work.", nextFocus: "Swim", version: 3))
}

@Test func textIsHeldUpFromAFailedSaveUntilOneWorks() {
    var drafts = typing("Mornings", over: review())
    #expect(!drafts.isHeldUp(monday), "typing alone holds nothing up")
    drafts.couldNotSave(monday)
    drafts.type(review("Mornings work."), over: review())
    drafts.refresh(review(version: 2, done: [.priorities]))
    #expect(drafts.isHeldUp(monday))
    let saved = drafts.unsaved(monday)!
    drafts.type(review("Mornings work well.", version: 2), over: review(version: 2))
    drafts.didSave(saved, as: review("Mornings work.", version: 3))
    #expect(drafts.unsaved(monday) != nil && !drafts.isHeldUp(monday))
}

@Test func onlyTextThatIsThereIsHeldUp() {
    var drafts = typing("Mornings", over: review())
    drafts.couldNotSave(monday)
    drafts.type(review(), over: review())
    #expect(!drafts.isHeldUp(monday))
    drafts.couldNotSave(monday)
    drafts.type(review("Mornings"), over: review())
    #expect(!drafts.isHeldUp(monday), "nothing was typed when that save failed")
}
