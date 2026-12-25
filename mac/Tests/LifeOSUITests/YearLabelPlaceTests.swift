import SwiftUI
import Testing

@testable import LifeOSUI

private func place(
    _ length: CGFloat, beside mark: ClosedRange<CGFloat>, isRibbon: Bool = false, today: CGFloat? = nil
) -> YearLabelPlace {
    YearLabelPlace(length: length, mark: mark, isRibbon: isRibbon, today: today, calendar: 230...1150)
}

@Test func inAPastYearALabelIsBesideItsMark() {
    #expect(place(200, beside: 600...618).x == 628)
}

@Test func aLabelWithNoRoomOnTheRightEndsBeforeItsMark() {
    let label = place(200, beside: 1000...1018)
    #expect(label.x == 790 && label.room >= 200)
    // A late Goal's tick is at today, and in December that is near the edge.
    #expect(place(200, beside: 1130...1130, today: 1130).x == 920)
}

@Test func aLabelStaysClearOfTodaysLine() {
    #expect(place(200, beside: 600...618, today: 1130).x == 628)
    #expect(place(200, beside: 600...618, today: 700).x == 390)
    // Too early in the year for either side: past the line.
    #expect(place(200, beside: 250...268, today: 298).x == 310)
    // Completed before its target, late in the year.
    #expect(place(200, beside: 1120...1138, today: 1050).x == 838)
}

@Test func aLongRibbonHoldsItsLabelAndAShortOneHasItBeside() {
    #expect(place(200, beside: 298...800, isRibbon: true, today: 298) == place(200, beside: 298...800, isRibbon: true))
    #expect(place(200, beside: 298...800, isRibbon: true).isInside)
    #expect(place(200, beside: 298...500, isRibbon: true).x == 510)
    #expect(place(200, beside: 1000...1140, isRibbon: true, today: 1000).x == 790)
    #expect(place(200, beside: 240...1140, isRibbon: true).isInside)
}

@Test func aLabelTooLongForEveryPlaceTakesTheOneWithTheMostRoom() {
    let label = place(2000, beside: 1000...1018)
    #expect(label.x == 230 && label.room == 760)
    #expect(place(2000, beside: 690...1150, isRibbon: true, today: 690).room == 450)
}

@MainActor @Test func aTextFitsInItsMeasuredWidth() {
    for text in ["Completed", "Run 5 km without stopping", "Know whether Fieldnote is wanted"] {
        let needed = NSHostingView(rootView: Text(text).type(12.5).fixedSize()).fittingSize.width
        #expect(Fonts.width(text, 12.5) >= needed)
    }
}
