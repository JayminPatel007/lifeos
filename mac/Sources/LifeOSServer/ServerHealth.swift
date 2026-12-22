import GRPCCore

/// Asks a server how it is, for whoever keeps it running.
public final class ServerHealth: Sendable {
    public enum Health: Equatable, Sendable { case healthy(version: String), databaseDown, silent }

    private let client: GRPCClient<GRPCRepository.Transport>
    private let connections: Task<Void, any Error>

    public init(host: String, port: Int) throws {
        let client = try GRPCRepository.client(host: host, port: port)
        self.client = client
        connections = Task { try await client.runConnections() }
    }

    deinit { connections.cancel() }

    public func check() async -> Health {
        // The server takes 3 seconds to say that its database is down.
        var options = CallOptions.defaults
        options.timeout = .seconds(5)
        options.waitForReady = false
        guard let reply = try? await Lifeos_V1_SystemService.Client(wrapping: client).ping(.init(), options: options)
        else { return .silent }
        return reply.dbOk ? .healthy(version: reply.serverVersion) : .databaseDown
    }
}
