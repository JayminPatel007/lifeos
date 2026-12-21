import Foundation
import GRPCCore
import GRPCNIOTransportHTTP2
import LifeOSDomain

/// The LifeOS server, over gRPC. It connects on the first call, and again
/// after the server goes away and comes back.
public final class GRPCRepository: LifeOSRepository {
    private let client: GRPCClient<HTTP2ClientTransport.Posix>
    private let connections: Task<Void, any Error>

    /// Bounds every call, so a dead server shows as unreachable soon.
    private static let options: CallOptions = {
        var options = CallOptions.defaults
        options.timeout = .seconds(2)
        options.waitForReady = false
        return options
    }()

    public init(host: String, port: Int) throws {
        let client = GRPCClient(
            transport: try .http2NIOPosix(
                target: .ipv4(address: host, port: port), transportSecurity: .plaintext))
        self.client = client
        connections = Task { try await client.runConnections() }
    }

    deinit { connections.cancel() }

    private var focus: Lifeos_V1_FocusService.Client<HTTP2ClientTransport.Posix> { .init(wrapping: client) }
    private var alignment: Lifeos_V1_AlignmentService.Client<HTTP2ClientTransport.Posix> { .init(wrapping: client) }
    private var cycles: Lifeos_V1_CycleService.Client<HTTP2ClientTransport.Posix> { .init(wrapping: client) }

    private func ask<T>(_ call: () async throws -> T) async throws(ServerRefusal) -> T {
        do {
            return try await call()
        } catch let refusal as ServerRefusal {
            throw refusal
        } catch let error as RPCError {
            switch error.code {
            case .invalidArgument, .alreadyExists, .notFound, .failedPrecondition:
                throw ServerRefusal(.refused, error.message)
            case .aborted:
                throw ServerRefusal(.changedElsewhere, "Someone else changed this day, so the change was not saved.")
            case .internalError:
                throw ServerRefusal(.refused, "The server hit an error. Try again.")
            default:
                throw ServerRefusal(.unreachable, "Could not reach the server.")
            }
        } catch {
            throw ServerRefusal(.unreachable, "Could not reach the server.")
        }
    }

    // MARK: Actions

    public func create(_ action: Action) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.createAction(
                .with {
                    $0.id = action.id.text
                    $0.title = action.title.text
                    $0.doDate = action.doDate.iso
                    $0.priority = Lifeos_V1_Priority(action.priority)
                    // Only a Project can be chosen. A Routine adds its own Actions.
                    if case .project(let project) = action.link { $0.projectID = project.text }
                }, options: Self.options)
        }
    }

    public func complete(_ id: RecordID<Action>, on day: Day) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.completeAction(
                .with { ($0.id, $0.on) = (id.text, day.iso) }, options: Self.options)
        }
    }

    public func reopen(_ id: RecordID<Action>) async throws(ServerRefusal) {
        try await ask { _ = try await focus.reopenAction(.with { $0.id = id.text }, options: Self.options) }
    }

    public func reschedule(_ id: RecordID<Action>, to day: Day) async throws(ServerRefusal) {
        try await ask {
            _ = try await focus.rescheduleAction(
                .with { ($0.id, $0.to) = (id.text, day.iso) }, options: Self.options)
        }
    }

    // MARK: Daily entry and Trackers

    public func save(_ entry: DailyEntry) async throws(ServerRefusal) {
        try await ask {
            _ = try await cycles.saveDailyEntry(
                .with {
                    $0.date = entry.date.iso
                    $0.successIds = entry.success.map(\.text)
                    $0.reflection = entry.reflection
                    $0.expectedVersion = entry.version
                }, options: Self.options)
        }
    }

    public func record(_ value: TrackedValue?, for tracker: RecordID<Tracker>, on day: Day, today: Day)
        async throws(ServerRefusal)
    {
        try await ask {
            guard let value else {
                _ = try await cycles.clearValue(
                    .with { ($0.trackerID, $0.on) = (tracker.text, day.iso) }, options: Self.options)
                return
            }
            _ = try await cycles.recordValue(
                .with {
                    ($0.trackerID, $0.on, $0.today) = (tracker.text, day.iso, today.iso)
                    $0.value = .with {
                        switch value {
                        case .number(let text): $0.number = text
                        case .scale(let point): $0.scale = UInt32(point)
                        case .yesNo(let yes): $0.yesNo = yes
                        }
                    }
                }, options: Self.options)
        }
    }

    // MARK: Reading a day

    public func snapshot(of day: Day, today: Day) async throws(ServerRefusal) -> DaySnapshot {
        try await ask {
            async let alignment = readAlignment()
            async let week = readWeek(of: day)
            async let focusToday = focus.listFocus(.with { $0.today = today.iso }, options: Self.options)
            async let entry = cycles.getDailyEntry(.with { $0.date = day.iso }, options: Self.options)
            async let duo = cycles.currentDuoCycle(.with { $0.today = today.iso }, options: Self.options)
            async let trackers = cycles.listTrackers(.init(), options: Self.options)
            async let values = cycles.listValues(
                .with { ($0.from, $0.to) = (day.iso, day.iso) }, options: Self.options)

            let duoCycle = try await duo
            return try await DaySnapshot(
                day: day, today: today, alignment: alignment,
                overdue: focusToday.open.filter { $0.timing == .backlog }.map { try Action($0.action) },
                week: week, entry: DailyEntry(entry.dailyEntry),
                duoCycle: duoCycle.hasDuoCycle ? DuoCycle(start: Day(wire: duoCycle.duoCycle.start)) : nil,
                trackers: trackers.trackers.filter { !$0.archived }.sorted { $0.position < $1.position }
                    .map(Tracker.init),
                values: Dictionary(
                    uniqueKeysWithValues: values.entries.compactMap { entry in
                        try TrackedValue(entry.value).map { (try RecordID(wire: entry.trackerID), $0) }
                    }))
        }
    }

    /// The server has no read for a week yet, so this asks for each day. A
    /// Focus Zone asked "as of" a day lists what was done on it and what is due on it.
    private func readWeek(of day: Day) async throws -> [DaySnapshot.Load] {
        try await inOrder(day.week) { [focus] day in
            let zone = try await focus.listFocus(.with { $0.today = day.iso }, options: Self.options)
            return DaySnapshot.Load(
                done: try zone.completedToday.map(Action.init),
                planned: try zone.open.filter { $0.timing == .today }.map { try Action($0.action) })
        }
    }

    /// The server has no read for all Goals yet, so this asks for each Life Aspiration.
    private func readAlignment() async throws -> Alignment {
        let list = try await alignment.listAspirations(.init(), options: Self.options).aspirations
        let boards = try await inOrder(list) { [alignment] aspiration in
            try await alignment.getAspirationDashboard(
                .with { $0.aspirationID = aspiration.id }, options: Self.options)
        }
        let goals = boards.flatMap(\.goals)
        return Alignment(
            aspirations: try list.map {
                LifeAspiration(id: try RecordID(wire: $0.id), title: $0.title, isActive: $0.activity == .active)
            },
            goals: try goals.map(\.goal).map {
                Goal(
                    id: try RecordID(wire: $0.id), aspiration: try RecordID(wire: $0.aspirationID),
                    title: $0.title, target: try Day(wire: $0.target), isActive: $0.status == .active)
            },
            projects: try goals.flatMap(\.projects).map {
                Project(
                    id: try RecordID(wire: $0.id), goal: try RecordID(wire: $0.goalID), title: $0.title,
                    isActive: $0.status == .active)
            },
            goalOfRoutine: Dictionary(
                uniqueKeysWithValues: try goals.flatMap(\.routines).map {
                    (try RecordID(wire: $0.id), try RecordID(wire: $0.goalID))
                }))
    }
}

/// Runs `work` on every item at once and returns the results in item order.
private func inOrder<Item: Sendable, Result: Sendable>(
    _ items: [Item], _ work: @escaping @Sendable (Item) async throws -> Result
) async throws -> [Result] {
    try await withThrowingTaskGroup(of: (Int, Result).self) { group in
        for (index, item) in items.enumerated() {
            group.addTask { (index, try await work(item)) }
        }
        var results: [Int: Result] = [:]
        for try await (index, result) in group { results[index] = result }
        return items.indices.compactMap { results[$0] }
    }
}

// MARK: Reading messages

private func unreadable(_ what: String) -> ServerRefusal {
    ServerRefusal(.refused, "The server sent \(what), which this app cannot read.")
}

extension RecordID {
    fileprivate init(wire text: String) throws {
        guard let id = Self(text) else { throw unreadable("the id “\(text)”") }
        self = id
    }
}

extension Day {
    fileprivate init(wire text: String) throws {
        guard let day = Day(iso: text) else { throw unreadable("the date “\(text)”") }
        self = day
    }
}

extension Action {
    fileprivate init(_ message: Lifeos_V1_Action) throws {
        guard let title = try? Title(message.title) else { throw unreadable("an Action without a title") }
        guard let priority = Priority(message.priority) else { throw unreadable("an unknown priority") }
        let link: Link =
            if message.hasProjectID {
                .project(try RecordID(wire: message.projectID))
            } else if message.hasRoutineID {
                .routine(try RecordID(wire: message.routineID))
            } else {
                .none
            }
        self.init(
            id: try RecordID(wire: message.id), title: title, doDate: try Day(wire: message.doDate),
            priority: priority, completedOn: message.hasCompletedOn ? try Day(wire: message.completedOn) : nil,
            link: link)
    }
}

extension DailyEntry {
    fileprivate init(_ message: Lifeos_V1_DailyEntry) throws {
        self.init(
            date: try Day(wire: message.date), success: try message.successIds.map { try RecordID(wire: $0) },
            reflection: message.reflection, version: message.version)
    }
}

extension Tracker {
    fileprivate init(_ message: Lifeos_V1_Tracker) throws {
        let kind: Kind =
            switch message.kind.kind {
            case .number(let number): .number(unit: number.unit, decimals: Int(number.decimals))
            case .scale: .scale
            case .yesNo: .yesNo
            case nil: throw unreadable("a Tracker without a kind")
            }
        self.init(id: try RecordID(wire: message.id), name: message.name, kind: kind)
    }
}

extension TrackedValue {
    fileprivate init?(_ message: Lifeos_V1_TrackedValue) {
        switch message.value {
        case .number(let text): self = .number(text)
        case .scale(let point): self = .scale(Int(point))
        case .yesNo(let yes): self = .yesNo(yes)
        case nil: return nil
        }
    }
}

extension Priority {
    fileprivate init?(_ message: Lifeos_V1_Priority) {
        guard let match = Priority.allCases.first(where: { Lifeos_V1_Priority($0) == message }) else { return nil }
        self = match
    }
}

extension Lifeos_V1_Priority {
    package init(_ priority: Priority) {
        self =
            switch priority {
            case .urgent: .urgent
            case .scheduled: .scheduled
            case .p1: .p1
            case .p2: .p2
            case .p3: .p3
            case .p4: .p4
            case .quick: .quick
            case .reminder: .reminder
            }
    }
}
