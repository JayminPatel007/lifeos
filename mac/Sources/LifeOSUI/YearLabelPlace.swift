import CoreGraphics

/// Where the label of a Goal's mark goes in the Year screen: beside the mark, and clear of
/// the mark and of today's line. Plain geometry, with no views.
struct YearLabelPlace: Equatable {
    let x: CGFloat
    /// How wide the label can be. It is less than its length only when no place is long enough.
    let room: CGFloat
    let isInside: Bool

    /// `today` is `nil` in another year than this one.
    init(length: CGFloat, mark: ClosedRange<CGFloat>, isRibbon: Bool, today: CGFloat?, calendar: ClosedRange<CGFloat>) {
        typealias Space = (from: CGFloat, to: CGFloat, isInside: Bool)
        var after: Space = (mark.upperBound + 10, calendar.upperBound, false)
        var before: Space = (calendar.lowerBound, mark.lowerBound - 10, false)
        var spaces: [Space] = []
        if let today, today > mark.upperBound {
            spaces = [(today + 12, after.to, false)]
            after.to = today - 12
        } else if let today, today < mark.lowerBound {
            spaces = [(before.from, today - 12, false)]
            before.from = today + 12
        }
        spaces = [after, before] + spaces
        if isRibbon {
            let inside: Space = (mark.lowerBound + 12, mark.upperBound - 12, true)
            spaces.insert(inside, at: mark.upperBound - mark.lowerBound > 400 ? 0 : spaces.count)
        }
        func room(_ space: Space) -> CGFloat { space.to - space.from }
        let space = spaces.first { room($0) >= length } ?? spaces.max { room($0) < room($1) }!
        x = space.to <= mark.lowerBound ? max(space.from, space.to - length) : space.from
        self.room = max(space.to - x, 0)
        isInside = space.isInside
    }
}
