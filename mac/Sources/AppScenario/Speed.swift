import AppDriving
import Foundation
import LifeOSDomain

/// Has the app time its own screens. For scripts/perf.sh, and in no run of every scenario.
extension Scenario {
    /// Starts of the app, each of which opens every screen five times.
    private static let starts = 3

    /// `times` is the file that the app adds to.
    func speed(times: URL) async throws {
        try await SampleLife.long.fill(repository, today: today)
        let beta = try await life().alignment.projects.first { $0.title == "Open the beta" }!
        for number in 1...200 {
            try await repository.create(
                Action(title: try Title("Answer tester \(number)"), doDate: today, priority: .p3, link: .project(beta.id)))
        }
        for _ in 0..<Self.starts {
            let app = Process()
            app.executableURL = URL(fileURLWithPath: arguments[3])
            app.arguments = [
                "--server", "127.0.0.1:\(server.port)", "--today", today.iso, "--theme", "dark", "--zoom", "100", "--background",
                "--time-screens", times.path,
            ]
            try app.run()
            app.waitUntilExit()
            guard app.terminationStatus == 0 else { throw Failure("the app could not time its screens") }
        }
    }
}
