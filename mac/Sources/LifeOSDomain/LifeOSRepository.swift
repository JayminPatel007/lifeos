/// Why the server did not do what was asked, in words to show.
public struct ServerRefusal: Error, Equatable {
    public enum Reason: Equatable, Sendable { case refused, changedElsewhere, unreachable }
    public let reason: Reason
    public let message: String
    public init(_ reason: Reason, _ message: String) { (self.reason, self.message) = (reason, message) }
}

public protocol ActionRepository: Sendable {
    func create(_ action: Action) async throws(ServerRefusal)
    func complete(_ id: RecordID<Action>, on day: Day) async throws(ServerRefusal)
    func reopen(_ id: RecordID<Action>) async throws(ServerRefusal)
    func reschedule(_ id: RecordID<Action>, to day: Day) async throws(ServerRefusal)
}

public protocol DailyEntryRepository: Sendable {
    /// Fails with `changedElsewhere` when the stored version is newer.
    func save(_ entry: DailyEntry) async throws(ServerRefusal)
}

public protocol TrackerRepository: Sendable {
    /// `nil` clears the day's value.
    func record(_ value: TrackedValue?, for tracker: RecordID<Tracker>, on day: Day, today: Day)
        async throws(ServerRefusal)
}

/// Reads one day across every aggregate.
public protocol DayReader: Sendable {
    func snapshot(of day: Day, today: Day) async throws(ServerRefusal) -> DaySnapshot
}

public typealias LifeOSRepository = ActionRepository & DailyEntryRepository & TrackerRepository & DayReader
