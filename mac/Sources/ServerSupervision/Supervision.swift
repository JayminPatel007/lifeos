/// Decides what brings the server up and keeps it up. It only sees what each
/// look found, so it reaches the same end from any starting point.
public struct Supervision: Sendable {
    public enum Look: Equatable, Sendable {
        case healthy(version: String)
        /// The server answers, but its database does not.
        case databaseDown(dockerRuns: Bool)
        /// The process runs and does not answer.
        case silent
        /// No process runs. `reason` is what the last one said as it stopped.
        case gone(dockerRuns: Bool, reason: String?)
    }
    public enum Step: Equatable, Sendable { case wait, openDocker, startDatabase, startServer, stopServer }
    public enum Status: Equatable, Sendable {
        case starting(String), running(version: String), down(String)
    }

    /// Docker is opened once. If the user quits it later, that was on purpose.
    private enum Docker { case notOpened, opening(looks: Int), opened }

    static let dockerPatience = 90, silencePatience = 10
    public static let dockerIsOff = "Docker is not running"

    public private(set) var status = Status.starting("Starting")
    private var docker = Docker.notOpened
    private var silentLooks = 0

    public init() {}

    public mutating func next(after look: Look) -> Step {
        if case .silent = look { silentLooks += 1 } else { silentLooks = 0 }
        switch look {
        case .healthy(let version):
            docker = .opened
            status = .running(version: version)
            return .wait
        case .silent:
            guard silentLooks >= Self.silencePatience else { return .wait }
            silentLooks = 0
            status = .down("The server does not answer")
            return .stopServer
        case .databaseDown(dockerRuns: false), .gone(dockerRuns: false, _):
            return waitForDocker()
        case .databaseDown(dockerRuns: true):
            docker = .opened
            status = .down("The database does not answer")
            return .startDatabase
        case .gone(dockerRuns: true, let reason):
            docker = .opened
            status = reason.map(Status.down) ?? .starting("Starting the server")
            return .startServer
        }
    }

    /// A step could not be done. The next look tries again.
    public mutating func failed(_ reason: String) { status = .down(reason) }

    private mutating func waitForDocker() -> Step {
        switch docker {
        case .notOpened:
            docker = .opening(looks: 0)
            status = .starting("Starting Docker")
            return .openDocker
        case .opening(let looks) where looks < Self.dockerPatience:
            docker = .opening(looks: looks + 1)
        case .opening, .opened:
            status = .down(Self.dockerIsOff)
        }
        return .wait
    }
}
