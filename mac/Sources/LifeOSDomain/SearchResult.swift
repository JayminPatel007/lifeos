import Foundation

/// What a search found. The server searches, so that `lifeos` and Raycast find the same.
public struct SearchResult: Equatable, Sendable {
    /// Where an Action is, and what became of it.
    public struct FoundAction: Hashable, Sendable {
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
        public enum Item: Hashable, Sendable {
            case topic(RecordID<Topic>), neuroBit(RecordID<NeuroBit>), person(RecordID<Person>), action(FoundAction)
            case lifeAspiration(RecordID<LifeAspiration>, isActive: Bool)
            /// `of` is the Life Aspiration that it serves, also through the Goal of a Project.
            case goal(RecordID<Goal>, of: RecordID<LifeAspiration>, Goal.Status)
            case project(RecordID<Project>, of: RecordID<LifeAspiration>, Project.Status)
            case interaction(RecordID<Interaction>, with: RecordID<Person>, on: Day)
            case reflection(Day), annualReview(Int)
            /// The notes of the week from this Monday.
            case weeklyReview(Day)
            /// `from` is its first Monday.
            case duoCycleReview(RecordID<DuoCycle>, from: Day)
        }
        public let item: Item
        /// An interaction has the name of its Person. Empty for a reflection and a review.
        public let title: String
        /// One line of its text, from just before what was found.
        public let excerpt: String
        public init(item: Item, title: String, excerpt: String = "") {
            (self.item, self.title, self.excerpt) = (item, title, excerpt)
        }
        public var id: Item { item }
    }

    /// The first ones, in order.
    public let hits: [Hit]
    /// How many there are in all.
    public let total: Int
    public init(hits: [Hit], total: Int) { (self.hits, self.total) = (hits, total) }
}
