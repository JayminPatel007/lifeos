import Testing

@testable import ServerSupervision

@Suite struct SupervisionTests {
    @Test func aLoginWithDockerOffOpensItOnceThenStartsTheServer() {
        var supervision = Supervision()
        #expect(supervision.next(after: .gone(dockerRuns: false, reason: nil)) == .openDocker)
        #expect(supervision.next(after: .gone(dockerRuns: false, reason: nil)) == .wait)
        #expect(supervision.status == .starting("Starting Docker"))
        #expect(supervision.next(after: .gone(dockerRuns: true, reason: nil)) == .startServer)
        #expect(supervision.next(after: .healthy(version: "1.2.0")) == .wait)
        #expect(supervision.status == .running(version: "1.2.0"))
    }

    @Test func dockerThatNeverStartsIsReported() {
        var supervision = Supervision()
        for _ in 0...Supervision.dockerPatience + 1 {
            _ = supervision.next(after: .gone(dockerRuns: false, reason: nil))
        }
        #expect(supervision.status == .down("Docker is not running"))
    }

    @Test func dockerTheUserQuitStaysQuit() {
        var supervision = Supervision()
        _ = supervision.next(after: .healthy(version: "1"))
        #expect(supervision.next(after: .databaseDown(dockerRuns: false)) == .wait)
        #expect(supervision.status == .down("Docker is not running"))
    }

    @Test func aStoppedDatabaseIsStartedAgain() {
        var supervision = Supervision()
        _ = supervision.next(after: .healthy(version: "1"))
        #expect(supervision.next(after: .databaseDown(dockerRuns: true)) == .startDatabase)
        #expect(supervision.status == .down("The database does not answer"))
    }

    @Test func aCrashedServerIsStartedAgainAndSaysWhy() {
        var supervision = Supervision()
        _ = supervision.next(after: .healthy(version: "1"))
        #expect(supervision.next(after: .gone(dockerRuns: true, reason: "error: no")) == .startServer)
        #expect(supervision.status == .down("error: no"))
    }

    @Test func onlyALastingSilenceStopsTheServer() {
        var supervision = Supervision()
        for _ in 1..<Supervision.silencePatience { #expect(supervision.next(after: .silent) == .wait) }
        _ = supervision.next(after: .healthy(version: "1"))
        for _ in 1..<Supervision.silencePatience { #expect(supervision.next(after: .silent) == .wait) }
        #expect(supervision.status == .running(version: "1"))
        #expect(supervision.next(after: .silent) == .stopServer)
    }
}
