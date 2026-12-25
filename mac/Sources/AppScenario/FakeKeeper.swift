import AppDriving
import Foundation
import GRPCCore
import GRPCNIOTransportHTTP2
import LifeOSServer

/// Answers backup calls as the menu bar program does, on a socket of its own. It has no data, and asks nobody:
/// whoever is asked for a restore here can only hear that it was cancelled, or wait.
final class FakeKeeper: Lifeos_V1_BackupService.SimpleServiceProtocol {
    let socket = FileManager.default.temporaryDirectory.appending(path: "lifeos-\(UUID().uuidString.prefix(8)).sock")
    private let state: State
    private let serving = Serving()

    private actor State {
        var kept: [Lifeos_V1_Backup]
        var asked: [String] = [], looks = 0, problem: String?
        /// Restores wait, as they do for an answer on the screen.
        var isHolding = false
        init(_ kept: [Lifeos_V1_Backup]) { self.kept = kept }
        func set(problem: String?) { self.problem = problem }
        func hold() { isHolding = true }
        func look() -> [Lifeos_V1_Backup] {
            looks += 1
            return kept
        }
        func make() throws -> Lifeos_V1_Backup {
            if let problem { throw RPCError(code: .failedPrecondition, message: problem) }
            kept.insert(FakeKeeper.backup("2027-01-28", "15:42", "manual"), at: 0)
            return kept[0]
        }
        func ask(_ id: String) { asked.append(id) }
    }
    private actor Serving {
        var task: Task<Void, any Error>?
        func set(_ task: Task<Void, any Error>) { self.task = task }
        func stop() { task?.cancel() }
    }

    /// `kept` is the newest first.
    init(_ kept: [Lifeos_V1_Backup]) { state = State(kept) }

    static func backup(_ day: String, _ time: String, _ reason: String) -> Lifeos_V1_Backup {
        .with {
            $0.id = "\(day.replacing("-", with: ""))-\(time.replacing(":", with: ""))00-\(reason)"
            ($0.madeAt, $0.reason, $0.bytes) = ("\(day)T\(time):00+01:00", reason, 60_000)
        }
    }

    func start() async throws {
        let transport = HTTP2ServerTransport.Posix(address: .unixDomainSocket(path: socket.path), transportSecurity: .plaintext)
        let server = GRPCServer(transport: transport, services: [self])
        await serving.set(Task { try await server.serve() })
        _ = try await transport.listeningAddress
    }
    func stop() async {
        await serving.stop()
        try? FileManager.default.removeItem(at: socket)
    }

    func fail(_ problem: String?) async { await state.set(problem: problem) }
    func hold() async { await state.hold() }
    var kept: [String] { get async { await state.kept.map(\.id) } }
    var asked: [String] { get async { await state.asked } }
    var looks: Int { get async { await state.looks } }

    func listBackups(request _: Lifeos_V1_ListBackupsRequest, context _: ServerContext) async -> Lifeos_V1_ListBackupsResponse {
        let kept = await state.look()
        return .with { $0.backups = kept }
    }
    func createBackup(request _: Lifeos_V1_CreateBackupRequest, context _: ServerContext) async throws -> Lifeos_V1_CreateBackupResponse {
        let made = try await state.make()
        return .with { $0.backup = made }
    }
    func restoreBackup(request: Lifeos_V1_RestoreBackupRequest, context _: ServerContext) async throws -> Lifeos_V1_RestoreBackupResponse {
        await state.ask(request.id)
        while await state.isHolding { try await Task.sleep(for: .milliseconds(50)) }
        return .with { $0.cancelled = true }
    }
}

/// A socket that takes every connection and never says a word, as a program that hangs does.
final class SilentSocket {
    let file = FileManager.default.temporaryDirectory.appending(path: "lifeos-\(UUID().uuidString.prefix(8)).sock")
    private let socket = Darwin.socket(AF_UNIX, SOCK_STREAM, 0)

    init() throws {
        var address = sockaddr_un()
        address.sun_family = sa_family_t(AF_UNIX)
        withUnsafeMutableBytes(of: &address.sun_path) { $0.copyBytes(from: Array(file.path.utf8)) }
        let bound = withUnsafePointer(to: &address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { bind(socket, $0, socklen_t(MemoryLayout<sockaddr_un>.size)) }
        }
        guard bound == 0, listen(socket, 16) == 0 else { throw Failure("no socket at \(file.path)") }
    }
    deinit {
        close(socket)
        try? FileManager.default.removeItem(at: file)
    }
}
