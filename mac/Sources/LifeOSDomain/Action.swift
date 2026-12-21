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

    public init(
        id: RecordID<Action> = RecordID(), title: Title, doDate: Day, priority: Priority,
        completedOn: Day? = nil, link: Link = .none, topics: [RecordID<Topic>] = []
    ) {
        (self.id, self.title, self.doDate, self.priority, self.completedOn, self.link, self.topics) =
            (id, title, doDate, priority, completedOn, link, topics)
    }

    public var isDone: Bool { completedOn != nil }
    public func isOverdue(on today: Day) -> Bool { !isDone && doDate < today }
}
