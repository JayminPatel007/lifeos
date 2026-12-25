import Foundation
import GRPCCore
import GRPCNIOTransportHTTP2
import LifeOSServer
import ServerSupervision

/// Answers `lifeos backup` with the functions that the menu uses, so a restore asks the user on screen here too.
/// docs/adr/0003-the-menu-bar-program-answers-backup-calls.md says why nothing may skip that.
struct BackupCalls: Lifeos_V1_BackupService.SimpleServiceProtocol {
    let menu: ServerMenu
    let installation: Installation

    /// Until this program ends. The backups go on without it, so a failure only goes to the log.
    func answer() {
        Task {
            do {
                let socket = try listen(on: BackupSocket.file(host: "127.0.0.1", port: installation.serverPort))
                let transport = HTTP2ServerTransport.Posix(
                    listeningSocketDescriptor: Int(socket), transportSecurity: .plaintext)
                try await GRPCServer(transport: transport, services: [self]).serve()
            } catch {
                let reason = (error as? Failure)?.reason ?? "\(error)"
                FileHandle.standardError.write(Data("lifeos backup does not work: \(reason)\n".utf8))
            }
        }
    }

    func listBackups(request _: Lifeos_V1_ListBackupsRequest, context _: ServerContext) -> Lifeos_V1_ListBackupsResponse {
        .with { $0.backups = installation.backups().map(message) }
    }

    func createBackup(request _: Lifeos_V1_CreateBackupRequest, context _: ServerContext) async throws
        -> Lifeos_V1_CreateBackupResponse
    {
        do {
            let backup = try await menu.backUp()
            return .with { $0.backup = message(backup) }
        } catch { throw await refusal(error.reason) }
    }

    func restoreBackup(request: Lifeos_V1_RestoreBackupRequest, context: ServerContext) async throws
        -> Lifeos_V1_RestoreBackupResponse
    {
        let file = try file(of: request.source)
        let result = await menu.restore(file)
        // Such as after Control-C. Then nobody else says how it ended.
        if context.cancellation.isCancelled { await menu.tell(result, of: file) }
        switch result {
        case .back(let before): return .with { $0.beforeRestore = message(before) }
        case .cancelled: return .with { $0.cancelled = true }
        case .failed(let reason): throw await refusal(reason)
        }
    }

    private func file(of source: Lifeos_V1_RestoreBackupRequest.OneOf_Source?) throws -> URL {
        switch source {
        case .id(let id):
            guard let backup = installation.backups().first(where: { $0.id == id }) else {
                throw RPCError(code: .notFound, message: "no backup has the id \(id)")
            }
            return backup.file
        case .path(let path):
            var isFolder: ObjCBool = false
            guard path.hasPrefix("/"), FileManager.default.fileExists(atPath: path, isDirectory: &isFolder), !isFolder.boolValue
            else { throw RPCError(code: .invalidArgument, message: "there is no file \(path)") }
            return URL(fileURLWithPath: path)
        case nil: throw RPCError(code: .invalidArgument, message: "say which backup to restore")
        }
    }

    /// The data is as it was after each of these.
    private func refusal(_ reason: String) async -> RPCError {
        RPCError(code: .failedPrecondition, message: await menu.readable(reason))
    }

    private func message(_ backup: Backup) -> Lifeos_V1_Backup {
        .with {
            $0.id = backup.id
            $0.madeAt = backup.madeAt.formatted(
                Date.ISO8601FormatStyle(timeZoneSeparator: .colon, timeZone: Calendar.ofBackups.timeZone))
            $0.reason = backup.reason.name
            $0.bytes = Int64((try? backup.file.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0)
        }
    }
}

/// A socket that only this user can open, in a folder that only this user can look into. It gets its name when it is
/// ready, over one that a crash left. A program that listens there already keeps it.
private func listen(on file: URL) throws -> Int32 {
    let folder = file.deletingLastPathComponent(), new = file.appendingPathExtension("new")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: folder.path)
    try? FileManager.default.removeItem(at: new)

    func open(_ use: (Int32, UnsafePointer<sockaddr>, socklen_t) -> Int32, _ file: URL) throws -> Int32 {
        var address = sockaddr_un()
        address.sun_family = sa_family_t(AF_UNIX)
        let path = Array(file.path.utf8)
        guard path.count < MemoryLayout.size(ofValue: address.sun_path) else {
            throw Failure(reason: "\(file.path) is too long for a socket")
        }
        withUnsafeMutableBytes(of: &address.sun_path) { $0.copyBytes(from: path) }
        let socket = Darwin.socket(AF_UNIX, SOCK_STREAM, 0)
        let result = withUnsafePointer(to: &address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                use(socket, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        guard result == 0 else {
            defer { close(socket) }
            throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO)
        }
        return socket
    }

    if let other = try? open(connect, file) {
        close(other)
        throw Failure(reason: "another program answers at \(file.path) already")
    }
    let socket = try open(bind, new)
    guard chmod(new.path, 0o600) == 0, Darwin.listen(socket, 16) == 0, rename(new.path, file.path) == 0 else {
        defer { close(socket) }
        throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO)
    }
    return socket
}
