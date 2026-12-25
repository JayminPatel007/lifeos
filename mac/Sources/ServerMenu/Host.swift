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
        case .openDocker: try await run("open", "-gj", "-a", "Docker")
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
    func save(_ reason: Backup.Reason) async throws(Failure) {
        do {
            try await run(
                installation.backupScript.path, "save", installation.backupFolder.path, reason.name,
                environment: [
                    "LIFEOS_COMPOSE_PROJECT": installation.composeProject,
                    "LIFEOS_COMPOSE_FILE": installation.composeFile.path,
                    "LIFEOS_DB_PORT": String(installation.databasePort),
                ], endsWhenCancelled: true)
        } catch {
            if Task.isCancelled { throw Failure(reason: "it took too long. Check that Docker answers, then try again") }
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
            "docker", "compose", "-p", installation.composeProject, "-f", installation.composeFile.path,
            "up", "-d", "--wait", environment: ["LIFEOS_DB_PORT": String(installation.databasePort)])
    }

    private func dockerRuns() async -> Bool {
        (try? await run("docker", "version", "--format", "{{.Server.Version}}", endsWhenCancelled: true)) != nil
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

    /// Runs a command to its end. Its last line of output is the reason it failed.
    private func run(
        _ command: String..., environment: [String: String] = [:], endsWhenCancelled: Bool = false
    ) async throws(Failure) {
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
        let text = await withTaskCancellationHandler {
            await result.value
        } onCancel: {
            if endsWhenCancelled { process.terminate() }
        }
        guard process.terminationStatus == 0 else {
            let line = text.split(separator: "\n").last ?? "\(command[0]) failed"
            throw Failure(reason: String(line.trimmingPrefix("error: ")))
        }
    }
}
