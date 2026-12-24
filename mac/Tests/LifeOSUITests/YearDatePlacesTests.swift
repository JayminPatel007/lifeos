import CoreGraphics
import Testing

@testable import LifeOSUI

private func places(_ marks: [CGFloat], length: CGFloat = 100) -> [YearDatePlaces.Place] {
    YearDatePlaces(marks: marks, in: 230...1150) { _ in length }.places
}

@Test func aDateHasItsLabelOnTheRight() {
    #expect(places([400, 600]) == [
        .init(x: 400, dates: 0..<1, label: (410, 100)), .init(x: 600, dates: 1..<2, label: (610, 100)),
    ])
}

@Test func nearTheEdgeOrTheNextDateALabelGoesLeftOrIsCut() {
    #expect(places([1120])[0].label! == (1010, 100))
    #expect(places([400, 480])[0].label! == (290, 100), "the next mark is too close on the right")
    // Neither side has room for all of it, so it has the side with more.
    #expect(places([320, 380])[0].label! == (230, 80))
    let close = places([260, 345, 400, 480])
    #expect(close[0].label! == (270, 60))
    #expect(close[1].label == nil, "too little room to read any of it")
    for (this, next) in zip(close, close.dropFirst()) { #expect((this.label.map { $0.x + $0.room } ?? 0) < next.x) }
}

@Test func datesThatWouldTouchAreOneMark() {
    let near = places([400, 405, 413, 414, 600])
    #expect(near.map(\.dates) == [0..<3, 3..<4, 4..<5])
}
