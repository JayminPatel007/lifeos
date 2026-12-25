import AppDriving
import Foundation
import LifeOSDomain
import LifeOSServer

// AppScenario <dark|light|changes|editing|details|past-days|goals|planning|typing|keyboard|knowledge|crowded|zoom|palette|palette-actions|palette-questions|backups|zen|extensions|first-use> <server binary> <app binary> <database URL> <screenshot directory>
// Run it with scripts/mac-e2e.sh, which also makes the databases.
// The scenario "speed" is only for scripts/perf.sh.
let arguments = CommandLine.arguments
guard arguments.count == 6 else { fatalError("usage: AppScenario <name> <server> <app> <database> <screenshots>") }

@MainActor final class Scenario {
    let today = Day(iso: "2027-01-28")!
    let server: Server
    let repository: GRPCRepository
    let shots: URL
    private(set) var apps: [AppDriver] = []

    init() throws {
        shots = URL(fileURLWithPath: arguments[5], isDirectory: true)
        try FileManager.default.createDirectory(at: shots, withIntermediateDirectories: true)
        server = try Server(binary: arguments[2], database: arguments[4])
        repository = try GRPCRepository(host: "127.0.0.1", port: server.port)
    }

    func open(
        _ theme: String = "dark", on day: Day? = nil, zoom: Int = 100, extensions: URL? = nil, reminders: URL? = nil,
        backups: URL? = nil
    ) throws -> AppDriver {
        let app = try AppDriver(
            binary: arguments[3],
            arguments: [
                "--server", "127.0.0.1:\(server.port)", "--today", (day ?? today).iso, "--theme", theme, "--zoom", "\(zoom)",
                "--extensions", extensions?.path ?? "none",
            ] + (reminders.map { ["--reminders", $0.path] } ?? []) + (backups.map { ["--backups", $0.path] } ?? []))
        apps.append(app)
        return app
    }
    func stop() {
        apps.forEach { $0.quit() }
        server.stop()
    }

    func shoot(_ app: AppDriver, _ name: String) throws {
        try app.snapshot(to: shots.appending(path: "\(name).png"))
        print("  saved \(name).png")
    }
    func check(_ condition: Bool, _ what: String) throws {
        guard condition else { throw Failure("expected \(what)") }
        print("  ok: \(what)")
    }
    /// Waits for what the server stores, because the app saves on its own time.
    func stored(_ what: String, _ condition: () async throws -> Bool) async throws {
        let deadline = Date().addingTimeInterval(5)
        while !(try await condition()) {
            guard Date() < deadline else { throw Failure("the server to store \(what)") }
            try await Task.sleep(for: .milliseconds(50))
        }
        print("  ok: the server stored \(what)")
    }
    func life() async throws -> LifeData { try await repository.life(today: today, week: today.monday) }
}

let scenario = try Scenario()
do {
    switch arguments[1] {
    case "dark", "light": try await scenario.screens(arguments[1])
    case "changes": try await scenario.changes()
    case "editing": try await scenario.editing()
    case "details": try await scenario.details()
    case "past-days": try await scenario.pastDays()
    case "goals": try await scenario.goals()
    case "planning": try await scenario.planning()
    case "typing": try await scenario.typing()
    case "keyboard": try await scenario.keyboard()
    case "knowledge": try await scenario.knowledge()
    case "crowded": try await scenario.crowded()
    case "zoom": try await scenario.zoom()
    case "palette": try await scenario.palette()
    case "palette-actions": try await scenario.paletteActions()
    case "palette-questions": try await scenario.paletteQuestions()
    case "backups": try await scenario.backups()
    case "zen": try await scenario.zen()
    case "extensions": try await scenario.extensions()
    case "first-use": try await scenario.firstUse()
    case "speed": try await scenario.speed(times: scenario.shots.appending(path: "app.jsonl"))
    default: throw Failure("there is no scenario “\(arguments[1])”")
    }
    scenario.stop()
    print("PASSED \(arguments[1])")
    exit(0)
} catch {
    try? scenario.apps.last.map { try scenario.shoot($0, "FAILED-\(arguments[1])") }
    scenario.stop()
    print("FAILED \(arguments[1]): \(error)")
    exit(1)
}
