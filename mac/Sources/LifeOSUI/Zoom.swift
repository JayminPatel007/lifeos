import CoreGraphics

/// How large the app shows itself: 100% is the size that `docs/design.md` gives in points.
public struct Zoom: Equatable, Comparable, Sendable {
    public static let actualSize = Zoom(percent: 100)
    /// The least room, in the points of the design, that every screen still fits in.
    public static let leastRoom = CGSize(width: 960, height: 600)
    private static let step = 10, largest = 200

    public let percent: Int
    /// Takes the nearest size there is.
    public init(percent: Int) {
        self.percent = min(max((percent + Self.step / 2) / Self.step * Self.step, 100), Self.largest)
    }

    public var factor: CGFloat { CGFloat(percent) / 100 }
    /// The smallest window that has all of a screen at this size.
    public var leastWindow: CGSize { CGSize(width: Self.leastRoom.width * factor, height: Self.leastRoom.height * factor) }

    /// The largest size whose window fits on a screen with this much `room`.
    public static func largest(in room: CGSize) -> Zoom {
        let fits = min(room.width / leastRoom.width, room.height / leastRoom.height) * 100
        // Down to a whole step, but not for a rounding error.
        return Zoom(percent: Int(fits + 0.01) / step * step)
    }

    public func larger(in room: CGSize) -> Zoom { min(Zoom(percent: percent + Self.step), max(self, .largest(in: room))) }
    public var smaller: Zoom { Zoom(percent: percent - Self.step) }

    public static func < (a: Zoom, b: Zoom) -> Bool { a.percent < b.percent }
}
