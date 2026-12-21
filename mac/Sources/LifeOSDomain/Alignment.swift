import Foundation

/// An id that cannot be mixed up with the id of another kind of record.
public struct RecordID<Record>: Hashable, Sendable {
    public let uuid: UUID
    public init(_ uuid: UUID = UUID()) { self.uuid = uuid }
    public init?(_ text: String) {
        guard let uuid = UUID(uuidString: text) else { return nil }
        self.uuid = uuid
    }
    public var text: String { uuid.uuidString.lowercased() }
}

/// 1 to 200 characters, with no space around them.
public struct Title: Hashable, Sendable {
    public static let maxCharacters = 200
    public let text: String

    public enum Invalid: Error, Equatable { case empty, tooLong }

    public init(_ raw: String) throws(Invalid) {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty { throw .empty }
        if trimmed.unicodeScalars.count > Self.maxCharacters { throw .tooLong }
        text = trimmed
    }
}

public struct LifeAspiration: Identifiable, Equatable, Sendable {
    public let id: RecordID<LifeAspiration>
    public let title: String
    public let isActive: Bool
    public init(id: RecordID<LifeAspiration>, title: String, isActive: Bool) {
        (self.id, self.title, self.isActive) = (id, title, isActive)
    }
}

public struct Goal: Identifiable, Equatable, Sendable {
    public let id: RecordID<Goal>
    public let aspiration: RecordID<LifeAspiration>
    public let title: String
    public let target: Day
    public let isActive: Bool
    public init(id: RecordID<Goal>, aspiration: RecordID<LifeAspiration>, title: String, target: Day, isActive: Bool) {
        (self.id, self.aspiration, self.title, self.target, self.isActive) =
            (id, aspiration, title, target, isActive)
    }
}

public struct Project: Identifiable, Equatable, Sendable {
    public let id: RecordID<Project>
    public let goal: RecordID<Goal>
    public let title: String
    public let isActive: Bool
    public init(id: RecordID<Project>, goal: RecordID<Goal>, title: String, isActive: Bool) {
        (self.id, self.goal, self.title, self.isActive) = (id, goal, title, isActive)
    }
}

public enum Routine {}

/// A Life Aspiration's color, given out in creation order and starting
/// again after the eighth.
public enum Hue: Int, CaseIterable, Sendable {
    case coral, indigo, violet, green, cyan, lime, rose, tan
    init(position: Int) { self = Self.allCases[position % Self.allCases.count] }
}

/// What every Action is for: Actions belong to Projects and Routines, those
/// to Goals, and Goals to Life Aspirations.
public struct Alignment: Equatable, Sendable {
    /// In creation order.
    public let aspirations: [LifeAspiration]
    public let goals: [Goal]
    public let projects: [Project]
    private let goalOfRoutine: [RecordID<Routine>: RecordID<Goal>]

    public init(
        aspirations: [LifeAspiration], goals: [Goal], projects: [Project],
        goalOfRoutine: [RecordID<Routine>: RecordID<Goal>]
    ) {
        (self.aspirations, self.goals, self.projects, self.goalOfRoutine) =
            (aspirations, goals, projects, goalOfRoutine)
    }

    public func goal(servedBy action: Action) -> Goal? {
        let id: RecordID<Goal>? =
            switch action.link {
            case .none: nil
            case .project(let project): projects.first { $0.id == project }?.goal
            case .routine(let routine): goalOfRoutine[routine]
            }
        return goals.first { $0.id == id }
    }

    public func aspiration(of goal: Goal) -> LifeAspiration? {
        aspirations.first { $0.id == goal.aspiration }
    }

    public func hue(of aspiration: RecordID<LifeAspiration>) -> Hue? {
        aspirations.firstIndex { $0.id == aspiration }.map(Hue.init(position:))
    }
}
