import Foundation
import LifeOSServer
import ServerSupervision

struct Failure: Error { let reason: String }

/// Docker, Postgres, and the server process on this Mac.
actor Host {
    private let installation: Installation
    private let health: ServerHealth
    private var process: Process?
    /// Held open while this program lives. The server stops when it closes.
    private var lifeline: Pipe?
    private var hasStarted = false

    init(_ installation: Installation) throws {
        self.installation = installation
        health = try ServerHealth(host: "127.0.0.1", port: installation.serverPort)
    }

    func look() async -> Supervision.Look {
        guard let process, process.isRunning else {
            return .gone(dockerRuns: await dockerRuns(), reason: hasStarted ? lastLogLine() : nil)
        }
        switch await health.check() {
        case .healthy(let version): return .healthy(version: version)
        case .databaseDown: return .databaseDown(dockerRuns: await dockerRuns())
        case .silent: return .silent
        }
    }

    func take(_ step: Supervision.Step) async throws(Failure) {
        switch step {
        case .wait: break
        case .openDocker: try await run(["open", "-gj", "-a", "Docker"])
        case .startDatabase: try await startDatabase()
        case .startServer:
            try await startDatabase()
            try startServer()
        case .stopServer: stopServer()
        }
    }

    func stopServer() {
        guard let process, process.isRunning else { return }
        process.terminate()
        let deadline = Date().addingTimeInterval(5)
        while process.isRunning, Date() < deadline { usleep(50_000) }
        if process.isRunning { kill(process.processIdentifier, SIGKILL) }
        while process.isRunning { usleep(10_000) }
        self.process = nil
        hasStarted = false
    }

    /// Saves the database to a new file while the server runs. Cancelling it ends the script, which then leaves no file.
    @discardableResult
    func save(_ reason: Backup.Reason) async throws(Failure) -> Backup {
        let file = try await backupScript("save", installation.backupFolder.path, reason.name)
        guard let backup = Backup(file: URL(fileURLWithPath: file), calendar: .ofBackups) else {
            throw Failure(reason: "\(file) is not named as a backup")
        }
        return backup
    }

    /// Stops the server, and makes the data that of `file`. Gives the backup of how it was before.
    /// The data changes in one step at the end, so whatever stops this leaves the old or the new, complete.
    func restore(_ file: URL) async throws(Failure) -> Backup {
        stopServer()
        let before: Backup
        do { before = try await save(.beforeRestore) } catch {
            throw Failure(reason: "what you have now could not be backed up, so nothing was restored: \(error.reason)")
        }
        try await backupScript("restore", file.path, installation.server.path)
        // The change is not in the restored data. Taking it back could add a DuoCycle that the backup does not have.
        try? FileManager.default.removeItem(at: installation.lastChange)
        return before
    }

    /// Copies the backups that the folder lacks. Cancelling it leaves the copies that are complete.
    func copyBackups(to folder: URL) async throws(Failure) -> Copying {
        let line = try await run([installation.program.path, "--copy-backups", folder.path], endsWhenCancelled: true)
        do { return try JSONDecoder().decode(Copying.self, from: Data(line.utf8)) } catch { throw Failure(reason: line) }
    }

    /// Runs `backup.sh`, and gives the last line it prints.
    @discardableResult
    private func backupScript(_ arguments: String...) async throws(Failure) -> String {
        do {
            return try await run(
                [installation.backupScript.path] + arguments,
                environment: [
                    "LIFEOS_COMPOSE_PROJECT": installation.composeProject,
                    "LIFEOS_COMPOSE_FILE": installation.composeFile.path,
                    "LIFEOS_DB_PORT": String(installation.databasePort),
                ], limit: .seconds(600), endsWhenCancelled: true)
        } catch {
            throw await dockerRuns() ? error : Failure(reason: Supervision.dockerIsOff)
        }
    }

    private func startServer() throws(Failure) {
        do {
            let process = Process(), lifeline = Pipe(), log = try openLog()
            process.executableURL = installation.server
            process.arguments = ["serve", "--addr", "127.0.0.1:\(installation.serverPort)", "--until-stdin-closes"]
            process.environment = ["DATABASE_URL": installation.databaseURL]
            (process.standardInput, process.standardOutput, process.standardError) = (lifeline, log, log)
            try process.run()
            (self.process, self.lifeline, hasStarted) = (process, lifeline, true)
        } catch { throw Failure(reason: "Cannot start the server: \(error.localizedDescription)") }
    }

    private func startDatabase() async throws(Failure) {
        try await run(
            ["docker", "compose", "-p", installation.composeProject, "-f", installation.composeFile.path, "up", "-d", "--wait"],
            environment: ["LIFEOS_DB_PORT": String(installation.databasePort)])
    }

    private func dockerRuns() async -> Bool {
        (try? await run(["docker", "version", "--format", "{{.Server.Version}}"], endsWhenCancelled: true)) != nil
    }

    private func openLog() throws -> FileHandle {
        let files = FileManager.default
        try files.createDirectory(at: installation.log.deletingLastPathComponent(), withIntermediateDirectories: true)
        if !files.fileExists(atPath: installation.log.path) { try Data().write(to: installation.log) }
        let handle = try FileHandle(forWritingTo: installation.log)
        try handle.seekToEnd()
        return handle
    }

    private func lastLogLine() -> String {
        let text = (try? String(contentsOf: installation.log, encoding: .utf8)) ?? ""
        let line = text.split(separator: "\n").last.map(String.init) ?? ""
        return line.hasPrefix("error: ") ? String(line.dropFirst(7)) : "The server stopped"
    }

    /// Runs a command to its end, and gives its last line of output. When it fails, that line is the reason.
    /// Time that the Mac sleeps does not count for `limit`.
    @discardableResult
    private func run(
        _ command: [String], environment: [String: String] = [:], limit: Duration? = nil, endsWhenCancelled: Bool = false
    ) async throws(Failure) -> String {
        let process = Process(), output = Pipe()
        process.executableURL = URL(fileURLWithPath: "/usr/bin/env")
        process.arguments = command
        process.environment = ProcessInfo.processInfo.environment.merging(environment) { $1 }
        (process.standardInput, process.standardOutput, process.standardError) = (FileHandle.nullDevice, output, output)
        // Process.waitUntilExit() can wait forever when two commands run at once.
        let (ended, end) = AsyncStream.makeStream(of: Never.self)
        process.terminationHandler = { _ in end.finish() }
        do { try process.run() } catch { throw Failure(reason: error.localizedDescription) }
        let result = Task.detached {
            let data = output.fileHandleForReading.readDataToEndOfFile()
            for await _ in ended {}
            return String(decoding: data, as: UTF8.self)
        }
        let timer = limit.map { limit in
            Task {
                try await Task.sleep(for: limit, clock: .suspending)
                process.terminate()
            }
        }
        let text = await withTaskCancellationHandler {
            await result.value
        } onCancel: {
            if endsWhenCancelled { process.terminate() }
        }
        timer?.cancel()
        let lastLine = text.split(separator: "\n").last.map(String.init)
        guard process.terminationStatus == 0 else {
            if let timer, case .success = await timer.result {
                throw Failure(reason: "it took too long. Check that Docker answers, then try again")
            }
            throw Failure(reason: lastLine.map { String($0.trimmingPrefix("error: ")) } ?? "\(command[0]) failed")
        }
        return lastLine ?? ""
    }
}
