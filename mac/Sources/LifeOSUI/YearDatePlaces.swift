import CoreGraphics

/// Where the fixed dates of the Year screen go on their one line. Marks that would touch become one, and each label
/// stays clear of the marks and labels beside it. Plain geometry, with no views.
struct YearDatePlaces: Equatable {
    struct Place: Equatable {
        let x: CGFloat
        /// The dates of this mark, by their place in the list.
        let dates: Range<Int>
        /// Where its label starts, and how wide it can be. `nil` when there is no room for one.
        let label: (x: CGFloat, room: CGFloat)?

        static func == (a: Place, b: Place) -> Bool {
            a.x == b.x && a.dates == b.dates && a.label?.x == b.label?.x && a.label?.room == b.label?.room
        }
    }
    let places: [Place]
    private static let apart: CGFloat = 14, gap: CGFloat = 10, leastRoom: CGFloat = 56

    /// `marks` are in order. `length` says how long the label of a mark with those dates is.
    init(marks: [CGFloat], in line: ClosedRange<CGFloat>, length: (Range<Int>) -> CGFloat) {
        var groups: [Range<Int>] = []
        for (index, x) in marks.enumerated() {
            if let last = groups.last, x - marks[last.lowerBound] < Self.apart {
                groups[groups.count - 1] = last.lowerBound..<index + 1
            } else {
                groups.append(index..<index + 1)
            }
        }
        // Up to where the line is taken.
        var taken = line.lowerBound
        var places: [Place] = []
        for (index, dates) in groups.enumerated() {
            let x = marks[dates.lowerBound], needed = length(dates)
            let next = index + 1 < groups.count ? marks[groups[index + 1].lowerBound] - Self.gap - 5 : line.upperBound
            let after = next - (x + Self.gap), before = x - Self.gap - taken
            var label: (x: CGFloat, room: CGFloat)?
            let isLeft = after < needed && before > after, room = min(isLeft ? before : after, needed)
            if room >= min(needed, Self.leastRoom) { label = (isLeft ? x - Self.gap - room : x + Self.gap, room) }
            taken = max(x + Self.gap, label.map { $0.x + $0.room + Self.gap } ?? 0)
            places.append(Place(x: x, dates: dates, label: label))
        }
        self.places = places
    }
}
