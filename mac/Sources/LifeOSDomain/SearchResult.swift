import Foundation

/// What a search found. The server searches, so that `lifeos` and Raycast find the same.
public struct SearchResult: Equatable, Sendable {
    /// Where an Action is, and what became of it.
    public struct FoundAction: Equatable, Sendable {
        public let id: RecordID<Action>
        public let doDate: Day
        public let completedOn: Day?
        public let droppedOn: Day?
        /// Only while it is open.
        public let waitingSince: Day?
        public init(
            id: RecordID<Action>, doDate: Day, completedOn: Day? = nil, droppedOn: Day? = nil, waitingSince: Day? = nil
        ) {
            (self.id, self.doDate, self.completedOn, self.droppedOn, self.waitingSince) =
                (id, doDate, completedOn, droppedOn, waitingSince)
        }
        /// "Action, 28 Jan", or what became of it, such as "Action, done 17 Jan".
        public func name(today: Day) -> String {
            let place =
                if let completedOn { "done \(completedOn.short(today: today))" } else if let droppedOn {
                    "dropped \(droppedOn.short(today: today))"
                } else if let waitingSince { "waiting since \(waitingSince.short(today: today))" } else {
                    doDate == today ? "today" : doDate.short(today: today)
                }
            return "Action, \(place)"
        }
    }

    public struct Hit: Identifiable, Equatable, Sendable {
        public enum Item: Equatable, Sendable {
            case topic(RecordID<Topic>), neuroBit(RecordID<NeuroBit>), person(RecordID<Person>), action(FoundAction)
            case interaction(RecordID<Interaction>, with: RecordID<Person>, on: Day)
        }
        public let item: Item
        /// An interaction has the name of its Person.
        public let title: String
        /// One line of its text, from just before what was found.
        public let excerpt: String
        public init(item: Item, title: String, excerpt: String = "") {
            (self.item, self.title, self.excerpt) = (item, title, excerpt)
        }
        public var id: UUID {
            switch item {
            case .topic(let id): id.uuid
            case .neuroBit(let id): id.uuid
            case .person(let id): id.uuid
            case .action(let action): action.id.uuid
            case .interaction(let id, _, _): id.uuid
            }
        }
    }

    /// The first ones, in order.
    public let hits: [Hit]
    /// How many there are in all.
    public let total: Int
    public init(hits: [Hit], total: Int) { (self.hits, self.total) = (hits, total) }
}
