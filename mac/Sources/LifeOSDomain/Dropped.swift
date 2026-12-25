/// What one drop let go of, each with the status it had before, so that the drop can be taken back.
public struct Dropped: Equatable, Sendable {
    public struct Before<Record, Status: Equatable & Sendable>: Equatable, Sendable {
        public let id: RecordID<Record>
        public let status: Status
        public init(_ id: RecordID<Record>, _ status: Status) { (self.id, self.status) = (id, status) }
    }
    /// It was open.
    public struct Item: Equatable, Sendable {
        public let id: RecordID<Action>
        /// The place of the star that it lost, among the success Actions of its day. 0 is the first.
        public let star: Int?
        public init(_ id: RecordID<Action>, star: Int? = nil) { (self.id, self.star) = (id, star) }
    }
    public let goal: Before<Goal, Goal.Status>?
    public let projects: [Before<Project, Project.Status>]
    /// Only when it was dropped by itself. Under a dropped Goal it keeps its status.
    public let routine: Before<Routine, Routine.Status>?
    public let actions: [Item]
    public init(
        goal: Before<Goal, Goal.Status>? = nil, projects: [Before<Project, Project.Status>] = [],
        routine: Before<Routine, Routine.Status>? = nil, actions: [Item] = []
    ) {
        (self.goal, self.projects, self.routine, self.actions) = (goal, projects, routine, actions)
    }

    /// It was dropped already.
    public var isEmpty: Bool { goal == nil && projects.isEmpty && routine == nil }
}
