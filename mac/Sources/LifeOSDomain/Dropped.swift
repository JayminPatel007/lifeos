/// What one drop let go of, each with the status it had before, so that the drop can be taken back.
public struct Dropped: Equatable, Sendable {
    public struct Before<Record, Status: Equatable & Sendable>: Equatable, Sendable {
        public let id: RecordID<Record>
        public let status: Status
        public init(_ id: RecordID<Record>, _ status: Status) { (self.id, self.status) = (id, status) }
    }
    public let goal: Before<Goal, Goal.Status>?
    public init(goal: Before<Goal, Goal.Status>? = nil) { self.goal = goal }

    /// It was dropped already.
    public var isEmpty: Bool { goal == nil }
}
