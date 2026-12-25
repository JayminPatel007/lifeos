import Foundation

public struct Topic: Identifiable, Equatable, Sendable {
    /// The most that one Goal, Action, NeuroBit, Person, or interaction can have.
    public static let maxPerItem = 5
    public let id: RecordID<Topic>
    public let title: String
    public let details: String
    public init(id: RecordID<Topic> = RecordID(), title: String, details: String = "") {
        (self.id, self.title, self.details) = (id, title, details)
    }
}

extension [Topic] {
    /// The one that `title` names. Two cannot differ only in case.
    public func named(_ title: String) -> Topic? {
        let key = title.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return first { $0.title.lowercased() == key }
    }
}

/// Something worth coming back to at the end of the year.
public struct Notable: Identifiable, Equatable, Sendable {
    public static let maxNote = 200
    public enum Item: Hashable, Sendable {
        case action(RecordID<Action>), goal(RecordID<Goal>), project(RecordID<Project>)
        case neuroBit(RecordID<NeuroBit>), person(RecordID<Person>)
        public var kind: Kind {
            switch self {
            case .action: .action
            case .goal: .goal
            case .project: .project
            case .neuroBit: .neuroBit
            case .person: .person
            }
        }
    }
    public enum Kind: CaseIterable, Sendable {
        case goal, project, action, neuroBit, person
        public var name: String {
            switch self {
            case .goal: "Goal"
            case .project: "Project"
            case .action: "Action"
            case .neuroBit: "NeuroBit"
            case .person: "Person"
            }
        }
        public var plural: String { self == .person ? "People" : name + "s" }
    }
    public let id: RecordID<Notable>
    public let item: Item
    public let title: String
    public let markedOn: Day
    public let note: String
    public init(id: RecordID<Notable> = RecordID(), item: Item, title: String, markedOn: Day, note: String) {
        (self.id, self.item, self.title, self.markedOn, self.note) = (id, item, title, markedOn, note)
    }
}

/// Something you took in or wrote down.
public struct NeuroBit: Identifiable, Equatable, Sendable {
    public enum Stage: CaseIterable, Sendable {
        case plan, viewing, completed
        public var name: String {
            switch self {
            case .plan: "Plan"
            case .viewing: "Viewing"
            case .completed: "Completed"
            }
        }
    }
    public enum Kind: Equatable, Sendable {
        case media(Stage, rating: Int?), note, document
        public var name: String {
            switch self {
            case .media: "Media"
            case .note: "Note"
            case .document: "Document"
            }
        }
    }
    /// What the NeuroBits screen lists.
    public enum Filter: String, CaseIterable, Sendable {
        case all = "All", media = "Media", notes = "Notes", documents = "Documents"
        public func includes(_ bit: NeuroBit) -> Bool {
            switch self {
            case .all: true
            case .media: bit.stage != nil
            case .notes: bit.kind == .note
            case .documents: bit.kind == .document
            }
        }
    }
    public let id: RecordID<NeuroBit>
    public let title: String
    public private(set) var kind: Kind
    public let url: String
    public let body: String
    public let topics: [RecordID<Topic>]
    public let version: Int64
    public init(
        id: RecordID<NeuroBit> = RecordID(), title: String, kind: Kind, url: String = "", body: String = "",
        topics: [RecordID<Topic>] = [], version: Int64 = 0
    ) {
        (self.id, self.title, self.kind, self.url, self.body, self.topics, self.version) =
            (id, title, kind, url, body, topics, version)
    }

    public var stage: Stage? { if case .media(let stage, _) = kind { stage } else { nil } }
    public var rating: Int? { if case .media(_, let rating) = kind { rating } else { nil } }

    public var changes: [Change<Stage>] {
        switch stage {
        case .plan: [Change(verb: "Start", status: .viewing), Change(verb: "Complete", status: .completed)]
        case .viewing: [Change(verb: "Complete", status: .completed)]
        case .completed: [Change(verb: "Rewatch", status: .viewing)]
        case nil: []
        }
    }
    /// Only Media has a stage. Leaving Completed clears the rating.
    public mutating func move(to stage: Stage) {
        guard case .media(_, let rating) = kind else { return }
        kind = .media(stage, rating: stage == .completed ? rating : nil)
    }
    /// Only completed Media has a rating, 1 to 5.
    public mutating func rate(_ stars: Int) {
        guard stage == .completed, (1...5).contains(stars) else { return }
        kind = .media(.completed, rating: stars)
    }
    /// "runningrewired.com"
    public var site: String { URL(string: url)?.host()?.replacing(/^www\./, with: "") ?? "" }

    public static func problem(withLink raw: String) -> String? {
        let text = raw.trimmingCharacters(in: .whitespaces)
        if text.isEmpty { return nil }
        let isWeb = text.hasPrefix("http://") || text.hasPrefix("https://")
        return isWeb && URL(string: text)?.host() != nil ? nil : "A link starts with http:// or https://"
    }
}

/// A NeuroBit where only its name shows.
public struct NeuroBitSummary: Identifiable, Equatable, Sendable {
    public let id: RecordID<NeuroBit>
    public let title: String
    public let kind: NeuroBit.Kind
    public init(id: RecordID<NeuroBit>, title: String, kind: NeuroBit.Kind) {
        (self.id, self.title, self.kind) = (id, title, kind)
    }
}

public struct Interaction: Identifiable, Equatable, Sendable {
    public let id: RecordID<Interaction>
    public let person: RecordID<Person>
    public let on: Day
    public let note: String
    /// What you talked about. The Person has Topics of their own.
    public let topics: [RecordID<Topic>]
    public init(
        id: RecordID<Interaction> = RecordID(), person: RecordID<Person>, on: Day, note: String,
        topics: [RecordID<Topic>] = []
    ) {
        (self.id, self.person, self.on, self.note, self.topics) = (id, person, on, note, topics)
    }
    public var firstLine: String { note.split(whereSeparator: \.isNewline).first.map(String.init) ?? "" }
}

public struct Person: Identifiable, Equatable, Sendable {
    public let id: RecordID<Person>
    public let name: String
    public let note: String
    public let topics: [RecordID<Topic>]
    public let version: Int64
    public init(
        id: RecordID<Person> = RecordID(), name: String, note: String = "", topics: [RecordID<Topic>] = [],
        version: Int64 = 0
    ) {
        (self.id, self.name, self.note, self.topics, self.version) = (id, name, note, topics, version)
    }
}

/// Everything in the Knowledge zone but the Topics, which every screen shares.
public struct KnowledgeData: Equatable, Sendable {
    /// By title.
    public private(set) var neuroBits: [NeuroBit]
    public let people: [Person]
    /// Newest first for each Person.
    private let interactions: [RecordID<Person>: [Interaction]]

    public init(neuroBits: [NeuroBit], people: [Person], interactions: [Interaction]) {
        self.neuroBits = neuroBits
        self.people = people
        self.interactions = Dictionary(grouping: interactions, by: \.person)
            .mapValues { $0.sorted { $0.on > $1.on } }
    }

    /// Takes what the server stored in a save, before everything is read again.
    public mutating func didStore(_ bit: NeuroBit) {
        guard let index = neuroBits.firstIndex(where: { $0.id == bit.id }), bit.version >= neuroBits[index].version else { return }
        neuroBits[index] = bit
    }

    public func interactions(with person: RecordID<Person>) -> [Interaction] { interactions[person] ?? [] }
    /// The ones that link to `topic`, newest first.
    public func interactions(about topic: RecordID<Topic>) -> [Interaction] {
        people.flatMap { interactions(with: $0.id) }.filter { $0.topics.contains(topic) }.sorted { $0.on > $1.on }
    }

    /// The one not spoken to for the longest first. Never comes before that.
    public var quietestFirst: [Person] {
        func last(_ p: Person) -> Day? { interactions(with: p.id).first?.on }
        return people.sorted { a, b in
            switch (last(a), last(b)) {
            case (nil, nil): a.name < b.name
            case (nil, _): true
            case (_, nil): false
            case (let x?, let y?): (x, a.name) < (y, b.name)
            }
        }
    }

    /// The Person to show: `chosen` while there is one, or else the one not spoken to for the longest.
    public func shown(_ chosen: RecordID<Person>?) -> RecordID<Person>? {
        people.contains { $0.id == chosen } ? chosen : quietestFirst.first?.id
    }
    public func neuroBits(in filter: NeuroBit.Filter) -> [NeuroBit] { neuroBits.filter(filter.includes) }
    /// The NeuroBit to show: `chosen` while the filter has it, or else the first in the order of the screen.
    public func shown(_ chosen: RecordID<NeuroBit>?, in filter: NeuroBit.Filter) -> RecordID<NeuroBit>? {
        let neuroBits = neuroBits(in: filter)
        if neuroBits.contains(where: { $0.id == chosen }) { return chosen }
        let media = NeuroBit.Stage.allCases.lazy.compactMap { stage in neuroBits.first { $0.stage == stage } }
        return (media.first ?? neuroBits.first { $0.kind == .note } ?? neuroBits.first)?.id
    }

    /// "8 weeks ago", for a gap of `days`.
    public static func ago(_ days: Int) -> String {
        days < 14 ? "\(days) days ago" : days < 91 ? "\(days / 7) weeks ago" : "\(days / 30) months ago"
    }
}

/// The Topics screen: is what I know helping a Goal?
public struct TopicsPlan: Equatable, Sendable {
    public struct Row: Identifiable, Equatable, Sendable {
        public var id: RecordID<Topic> { topic.id }
        public let topic: Topic
        /// Active Goals.
        public let goals: [Goal]
        public let neuroBits, people, interactions, openActions: Int
    }
    public struct Section: Identifiable, Equatable, Sendable {
        public let id: String
        public let hint: String
        public let rows: [Row]
    }
    public struct Card: Identifiable, Equatable, Sendable {
        public var id: RecordID<Goal> { goal.id }
        public let goal: Goal
        /// "6 NeuroBits, 2 people, 1 interaction to draw on"
        public let status: String
    }

    public let sections: [Section]
    public let cards: [Card]
    /// Active or not started, with no Topic.
    public let withoutTopic: [Goal]

    public init(_ life: LifeData, _ knowledge: KnowledgeData) {
        let active = life.alignment.activeGoals
        let rows = life.topics.sorted { $0.title.lowercased() < $1.title.lowercased() }.map { topic in
            Row(
                topic: topic, goals: active.filter { $0.topics.contains(topic.id) },
                neuroBits: knowledge.neuroBits.count { $0.topics.contains(topic.id) },
                people: knowledge.people.count { $0.topics.contains(topic.id) },
                interactions: knowledge.interactions(about: topic.id).count,
                openActions: life.actions.count { $0.isOpen && $0.topics.contains(topic.id) })
        }
        sections = [
            Section(id: "Feeding a Goal", hint: "", rows: rows.filter { !$0.goals.isEmpty }),
            Section(
                id: "Open Actions only", hint: "", rows: rows.filter { $0.goals.isEmpty && $0.openActions > 0 }),
            Section(
                id: "Resting", hint: "no Goal or open Action uses these",
                rows: rows.filter { $0.goals.isEmpty && $0.openActions == 0 }),
        ].filter { !$0.rows.isEmpty }
        cards = active.filter { !$0.topics.isEmpty }.map { goal in
            // An item counts once, even when two Topics share it.
            let shares = { (topics: [RecordID<Topic>]) in topics.contains(where: goal.topics.contains) }
            let bits = knowledge.neuroBits.count { shares($0.topics) }
            let people = knowledge.people.count { shares($0.topics) }
            let talks = Set(goal.topics.flatMap { knowledge.interactions(about: $0) }.map(\.id)).count
            let parts = [
                "\(bits) NeuroBit\(bits == 1 ? "" : "s")", people == 0 ? nil : people == 1 ? "1 person" : "\(people) people",
                talks == 0 ? nil : "\(talks) interaction\(talks == 1 ? "" : "s")",
            ]
            return Card(goal: goal, status: parts.compactMap { $0 }.joined(separator: ", ") + " to draw on")
        }
        let living = Set(life.alignment.aspirations.filter(\.isActive).map(\.id))
        withoutTopic = life.alignment.goals.filter {
            $0.topics.isEmpty && living.contains($0.aspiration) && $0.isAhead
        }
    }
}
