import Foundation

/// In Focus Zone order.
public enum Priority: Int, CaseIterable, Comparable, Sendable {
    case urgent, scheduled, p1, p2, p3, p4, quick, reminder

    public var name: String {
        switch self {
        case .urgent: "Urgent"
        case .scheduled: "Scheduled"
        case .p1: "P1"
        case .p2: "P2"
        case .p3: "P3"
        case .p4: "P4"
        case .quick: "Quick"
        case .reminder: "Reminder"
        }
    }

    public static func < (a: Priority, b: Priority) -> Bool { a.rawValue < b.rawValue }
}

public struct Action: Identifiable, Equatable, Sendable {
    public enum Link: Equatable, Sendable {
        case none
        case project(RecordID<Project>)
        case routine(RecordID<Routine>)
    }

    public let id: RecordID<Action>
    public let title: Title
    public let doDate: Day
    public let priority: Priority
    public let completedOn: Day?
    public let link: Link
    public let topics: [RecordID<Topic>]
    public let time: TimeOfDay?
    /// A Routine will store it when its day comes. Until then nothing can change it.
    public let isExpected: Bool

    public init(
        id: RecordID<Action> = RecordID(), title: Title, doDate: Day, priority: Priority,
        completedOn: Day? = nil, link: Link = .none, topics: [RecordID<Topic>] = [], time: TimeOfDay? = nil
    ) {
        (self.id, self.title, self.doDate, self.priority, self.completedOn, self.link, self.topics) =
            (id, title, doDate, priority, completedOn, link, topics)
        self.time = time
        isExpected = false
    }

    /// The Action `routine` will have on `day`. It has the same id each time it is worked out.
    init?(expectedOf routine: Routine, on day: Day) {
        guard let title = try? Title(routine.title) else { return nil }
        id = routine.id.expectedAction(on: day)
        (self.title, doDate, priority, completedOn) = (title, day, .p2, nil)
        (link, topics, time, isExpected) = (.routine(routine.id), [], nil, true)
    }

    public var isDone: Bool { completedOn != nil }
    public func isOverdue(on today: Day) -> Bool { !isDone && doDate < today }
}

extension RecordID<Routine> {
    fileprivate func expectedAction(on day: Day) -> RecordID<Action> {
        var bytes = uuid.uuid
        let number = UInt32(truncatingIfNeeded: Day(iso: "2000-01-01")!.days(until: day))
        withUnsafeMutableBytes(of: &bytes) { bytes in
            for index in 0..<4 { bytes[index] ^= UInt8(truncatingIfNeeded: number >> (8 * index)) }
        }
        return RecordID<Action>(UUID(uuid: bytes))
    }
}
