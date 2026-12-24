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

    /// What an Action can hold beside its plan. A new one has none of it.
    public struct Details: Equatable, Sendable {
        /// Over any number of lines, or empty.
        public var note = ""
        /// Whom it is about, such as the one to call.
        public var person: RecordID<Person>?
        /// The day it began to wait for someone else.
        public var waitingSince: Day?
        /// The last day on which doing it still counts.
        public var deadline: Day?
        public init() {}
    }

    public let id: RecordID<Action>
    public let title: Title
    public let doDate: Day
    public let priority: Priority
    public let completedOn: Day?
    /// The day it was let go. An Action is done, dropped, or open.
    public let droppedOn: Day?
    public let link: Link
    /// What it puts to use, beside its link and its Topics.
    public let neuroBit: RecordID<NeuroBit>?
    public let topics: [RecordID<Topic>]
    public let time: TimeOfDay?
    /// The days that passed with it still open on them, before it was moved.
    public let passedDays: Set<Day>
    public let details: Details
    /// A Routine will store it when its day comes. Until then nothing can change it.
    public let isExpected: Bool

    public init(
        id: RecordID<Action> = RecordID(), title: Title, doDate: Day, priority: Priority,
        completedOn: Day? = nil, droppedOn: Day? = nil, link: Link = .none, neuroBit: RecordID<NeuroBit>? = nil,
        topics: [RecordID<Topic>] = [], time: TimeOfDay? = nil, passedDays: Set<Day> = [],
        details: Details = Details()
    ) {
        (self.id, self.title, self.doDate, self.priority, self.completedOn, self.link, self.topics) =
            (id, title, doDate, priority, completedOn, link, topics)
        (self.droppedOn, self.neuroBit, self.time, self.passedDays) = (droppedOn, neuroBit, time, passedDays)
        self.details = details
        isExpected = false
    }

    /// The Action `routine` will have on `day`. It has the same id each time it is worked out.
    init?(expectedOf routine: Routine, on day: Day) {
        guard let title = try? Title(routine.title) else { return nil }
        id = routine.id.expectedAction(on: day)
        (self.title, doDate, priority, completedOn, droppedOn) = (title, day, .p2, nil, nil)
        (link, neuroBit, topics, time, passedDays, isExpected) = (.routine(routine.id), nil, [], nil, [], true)
        details = Details()
    }

    /// What it says beside its title.
    public var note: String { details.note }
    /// Whom it is about.
    public var person: RecordID<Person>? { details.person }
    /// The last day on which doing it still counts. The Do Date is the day it is planned for.
    public var deadline: Day? { details.deadline }
    /// How a deadline asks for attention.
    public enum DeadlineCall: Equatable, Sendable {
        /// It is near, or the Do Date is after it.
        case due(Day)
        case missed(Day)
    }
    public static let deadlineIsNear = 7
    /// What to say of its deadline on `today`. `nil` while there is time, and once it is done or dropped.
    public func deadlineCall(on today: Day) -> DeadlineCall? {
        guard isOpen, let deadline else { return nil }
        if deadline < today { return .missed(deadline) }
        return today.days(until: deadline) <= Self.deadlineIsNear || doDate > deadline ? .due(deadline) : nil
    }
    /// The day since which the next move is someone else's. Only an open Action waits.
    public var waitingSince: Day? { isOpen ? details.waitingSince : nil }
    public var isWaiting: Bool { waitingSince != nil }
    /// Whether it still waits, and did on `day`.
    public func isWaiting(on day: Day) -> Bool { waitingSince.map { $0 <= day } ?? false }
    public var isDone: Bool { completedOn != nil }
    public var isDropped: Bool { droppedOn != nil }
    public var isOpen: Bool { !isDone && !isDropped }
    /// Its Do Date has passed, and nobody else is to blame.
    public func isOverdue(on today: Day) -> Bool { isOpen && !isWaiting && doDate < today }
    /// Whether it belongs to `day`: it is due then, and was not dropped before
    /// that day had passed. A past day keeps the Actions it had.
    public func isOn(_ day: Day) -> Bool {
        passedDays.contains(day) || doDate == day && droppedOn.map { $0 > day } ?? true
    }
    /// Whether it was done by the end of `day`. Doing it later does not change that day.
    public func isDone(by day: Day) -> Bool { completedOn.map { $0 <= day } ?? false }

    /// What became of an Action after a day that it was left open on.
    public enum Sequel: Equatable, Sendable { case done(Day), dropped(Day), moved(to: Day) }
    /// `nil` while it is still open on `day`, and when `day` does not have it as not done.
    public func sequel(after day: Day) -> Sequel? {
        guard isOn(day), !isDone(by: day) else { return nil }
        if let completedOn { return .done(completedOn) }
        if let droppedOn { return .dropped(droppedOn) }
        return doDate == day ? nil : .moved(to: doDate)
    }
    /// Its Do Date, once that has passed without it. It may have been done that day after all.
    public func missedDay(before today: Day) -> Day? {
        isDropped || doDate >= today || isDone(by: doDate) ? nil : doDate
    }

    /// As it is after a move to `day`. A day before `today` keeps it.
    public func moved(to day: Day, today: Day) -> Action {
        Action(
            id: id, title: title, doDate: day, priority: priority, completedOn: completedOn, droppedOn: droppedOn,
            link: link, neuroBit: neuroBit, topics: topics, time: time,
            passedDays: passedDays.union(doDate < today ? [doDate] : []).subtracting([day]), details: details)
    }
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
