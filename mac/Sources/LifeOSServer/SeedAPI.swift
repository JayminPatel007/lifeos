import Foundation
import GRPCCore
import GRPCNIOTransportHTTP2
import LifeOSDomain

/// Creates the records that the app itself has no screen for yet. Only scenarios use it.
package final class SeedAPI: Sendable {
    private let client: GRPCClient<HTTP2ClientTransport.Posix>
    private let connections: Task<Void, any Error>

    package init(port: Int) throws {
        let client = GRPCClient(
            transport: try .http2NIOPosix(
                target: .ipv4(address: "127.0.0.1", port: port), transportSecurity: .plaintext))
        self.client = client
        connections = Task { try await client.runConnections() }
    }
    deinit { connections.cancel() }

    private var alignment: Lifeos_V1_AlignmentService.Client<HTTP2ClientTransport.Posix> { .init(wrapping: client) }
    private var cycles: Lifeos_V1_CycleService.Client<HTTP2ClientTransport.Posix> { .init(wrapping: client) }
    private var focus: Lifeos_V1_FocusService.Client<HTTP2ClientTransport.Posix> { .init(wrapping: client) }
    private func newID() -> String { UUID().uuidString.lowercased() }

    package func aspiration(_ title: String) async throws -> String {
        try await alignment.createAspiration(.with { ($0.id, $0.title) = (newID(), title) }).aspiration.id
    }

    package func activeGoal(_ title: String, aspiration: String, target: String) async throws -> String {
        let id = newID()
        _ = try await alignment.createGoal(
            .with { ($0.id, $0.aspirationID, $0.title, $0.target) = (id, aspiration, title, target) })
        _ = try await alignment.setGoalStatus(.with { ($0.goalID, $0.status) = (id, .active) })
        return id
    }

    package func activeProject(_ title: String, goal: String, target: String) async throws -> RecordID<Project> {
        let id = RecordID<Project>()
        _ = try await alignment.createProject(
            .with { ($0.id, $0.goalID, $0.title, $0.target) = (id.text, goal, title, target) })
        _ = try await alignment.setProjectStatus(.with { ($0.projectID, $0.status) = (id.text, .active) })
        return id
    }

    package func routineToday(_ title: String, goal: String, today: Day) async throws -> RecordID<Action> {
        let routine = newID(), action = RecordID<Action>()
        _ = try await alignment.createRoutine(.with { ($0.id, $0.goalID, $0.title) = (routine, goal, title) })
        _ = try await focus.addRoutineToday(
            .with { ($0.routineID, $0.actionID, $0.today, $0.priority) = (routine, action.text, today.iso, .p2) })
        return action
    }

    package func duoCycle(start: String, priority: String) async throws {
        _ = try await cycles.createDuoCycle(
            .with {
                ($0.id, $0.start) = (newID(), start)
                $0.priorities = [.with { $0.title = priority }]
            })
    }

    package func tracker(_ name: String, _ kind: Tracker.Kind) async throws -> RecordID<Tracker> {
        let id = RecordID<Tracker>()
        _ = try await cycles.defineTracker(
            .with {
                ($0.id, $0.name) = (id.text, name)
                $0.kind = .with {
                    switch kind {
                    case .number(let unit, let decimals): $0.number = .with { ($0.unit, $0.decimals) = (unit, UInt32(decimals)) }
                    case .scale: $0.scale = .init()
                    case .yesNo: $0.yesNo = .init()
                    }
                }
            })
        return id
    }
}
