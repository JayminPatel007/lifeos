import Foundation
import GRPCCore
import GRPCNIOTransportHTTP2
import LifeOSDomain

/// The menu bar program of an installed LifeOS, which keeps its backups, over the socket file that it listens on.
///
/// Each call has a connection of its own. So nothing is opened before the first one, and there is none to go stale
/// when that program starts again.
public struct GRPCBackups: BackupKeeper {
    private let socket: URL
    private let willAsk: @MainActor @Sendable () -> Void
    /// `BackupSocket.file(host:port:)` says which socket belongs to a server. `willAsk` is called before that program is
    /// told to ask the user something.
    public init(socket: URL, willAsk: @escaping @MainActor @Sendable () -> Void) { (self.socket, self.willAsk) = (socket, willAsk) }

    /// That program makes the file when it first runs. It can have stopped since.
    public var isThere: Bool { FileManager.default.fileExists(atPath: socket.path) }

    public func backups() async throws(BackupRefusal) -> [Backup] {
        let reply = try await call(for: .seconds(2), lost: "LifeOS cannot reach its backups. Its icon has to be in the menu bar.") {
            try await $0.listBackups(.init(), options: $1)
        }
        return try reply.backups.map(Backup.init)
    }

    public func backUp() async throws(BackupRefusal) -> Backup {
        // From here on, no answer means that nobody knows, and not that nobody is there.
        _ = try await backups()
        let lost = "LifeOS did not say whether it made a backup. Look at its icon in the menu bar."
        return try Backup(try await call(for: .seconds(60), lost: lost) { try await $0.createBackup(.init(), options: $1) }.backup)
    }

    public func restore(_ id: Backup.ID) async throws(BackupRefusal) -> Restored {
        await willAsk()
        // The question on the screen alone may take 5 of these minutes.
        let lost = "LifeOS did not say how the restore ended. Look at its icon in the menu bar."
        let reply = try await call(for: .seconds(600), lost: lost) { try await $0.restoreBackup(.with { $0.id = id }, options: $1) }
        return reply.cancelled ? .cancelled : .back
    }

    private typealias Client = Lifeos_V1_BackupService.Client<HTTP2ClientTransport.Posix>

    /// `lost` is what to say when no answer comes.
    private func call<T: Sendable>(
        for limit: Duration, lost: String, _ call: @Sendable (Client, CallOptions) async throws -> T
    ) async throws(BackupRefusal) -> T {
        var options = CallOptions.defaults
        (options.timeout, options.waitForReady) = (limit, false)
        do {
            let client = GRPCClient(
                transport: try .http2NIOPosix(
                    target: .unixDomainSocket(path: socket.path, authority: "localhost"), transportSecurity: .plaintext))
            let connection = Task { try await client.runConnections() }
            // Not a graceful end, which would wait for a program that hangs.
            defer { connection.cancel() }
            return try await call(Client(wrapping: client), options)
        } catch let error as RPCError where error.code == .failedPrecondition {
            throw BackupRefusal(error.message.prefix(1).uppercased() + error.message.dropFirst() + ".")
        } catch let error as RPCError where error.code == .notFound {
            throw BackupRefusal("That backup is not there any more.")
        } catch {
            throw BackupRefusal(lost)
        }
    }
}

extension Backup {
    /// "2026-12-26T09:12:00+01:00" is on the clock of the Mac already.
    fileprivate init(_ message: Lifeos_V1_Backup) throws(BackupRefusal) {
        let parts = message.madeAt.split(separator: "T")
        guard parts.count == 2, let day = Day(iso: String(parts[0])), let time = TimeOfDay(written: String(parts[1].prefix(5))) else {
            throw BackupRefusal("LifeOS has a backup without a time that it can read.")
        }
        self.init(id: message.id, day: day, time: time, reason: message.reason)
    }
}
