import AppDriving
import Foundation

/// The real server as its own process, on a database of its own.
final class Server {
    private let binary: String
    private var process: Process?
    private(set) var port = 0

    private let database: String

    init(binary: String, database: String) throws {
        (self.binary, self.database) = (binary, database)
        try start()
    }

    /// Starts on a free port first, and on the same port after a `stop`.
    func start() throws {
        let process = Process(), output = Pipe()
        process.executableURL = URL(fileURLWithPath: binary)
        process.arguments = ["serve", "--addr", "127.0.0.1:\(port)"]
        process.environment = ProcessInfo.processInfo.environment.merging(["DATABASE_URL": database]) { $1 }
        process.standardOutput = output
        try process.run()
        self.process = process
        var text = ""
        while !text.contains("\n") {
            let data = output.fileHandleForReading.availableData
            guard !data.isEmpty else { throw Failure("the server stopped before it listened") }
            text += String(decoding: data, as: UTF8.self)
        }
        guard let bound = text.split(whereSeparator: { $0 == ":" || $0.isNewline }).last.flatMap({ Int($0) })
        else { throw Failure("the server said: \(text)") }
        port = bound
    }

    func stop() {
        process?.terminate()
        process?.waitUntilExit()
        process = nil
    }
}
