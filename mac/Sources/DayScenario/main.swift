import Foundation
import LifeOSDomain
import LifeOSServer

// DayScenario <server binary> <app binary> <screenshot directory>
// Run it with scripts/mac-e2e.sh, which also makes the database.
let arguments = CommandLine.arguments
guard arguments.count == 4 else { fatalError("usage: DayScenario <server> <app> <screenshots>") }
let shots = URL(fileURLWithPath: arguments[3], isDirectory: true)
try FileManager.default.createDirectory(at: shots, withIntermediateDirectories: true)

let today = Day(iso: "2027-01-28")!
let server = try Server(binary: arguments[1])
var app: AppDriver?

@MainActor func open(_ theme: String) throws -> AppDriver {
    let driver = try AppDriver(
        binary: arguments[2], arguments: ["--server", "127.0.0.1:\(server.port)", "--today", today.iso, "--theme", theme])
    app = driver
    try driver.see("6 of 13 serve a Goal")
    return driver
}

func check(_ condition: Bool, _ what: String) throws {
    guard condition else { throw Failure("expected \(what)") }
    print("  ok: \(what)")
}

do {
    let repository = try GRPCRepository(host: "127.0.0.1", port: server.port)
    try await seed(SeedAPI(port: server.port), repository, today: today)
    func stored() async throws -> DaySnapshot { try await repository.snapshot(of: today, today: today) }
    func stored(_ title: String) async throws -> Action? {
        try await stored().week[today.weekday].actions.first { $0.title.text == title }
    }

    print("light theme")
    let light = try open("light")
    try light.press("Finish the pricing page draft, P1, serves Open Fieldnote to customers")
    try light.snapshot(to: shots.appending(path: "01-day-light.png"))
    light.quit()

    print("the approved day")
    let day = try open("dark")
    try day.press("Finish the pricing page draft, P1, serves Open Fieldnote to customers")
    try day.snapshot(to: shots.appending(path: "02-day.png"))

    print("complete and reopen an Action")
    try day.press("Complete Fix the sign-up email")
    try day.wait("the box to be checked") { try day.value(of: "Complete Fix the sign-up email") == "done" }
    try check(try await stored("Fix the sign-up email")?.completedOn == today, "the server stored it as done today")
    try day.snapshot(to: shots.appending(path: "03-completed.png"))
    try day.press("Complete Fix the sign-up email")
    try day.wait("the box to clear") { try day.value(of: "Complete Fix the sign-up email") == "open" }
    try check(try await stored("Fix the sign-up email")?.isDone == false, "the server stored it as open again")

    print("add an Action")
    try day.enter("Buy coffee", into: "New Action")
    try day.see("Buy coffee, P2")
    try check(try await stored("Buy coffee")?.doDate == today, "the server stored it for today")
    try day.see("6 of 14 serve a Goal")

    print("a fourth star is refused")
    try day.press("Star Buy coffee")
    try day.see("Three is the most for one day.")
    try check(try await stored().entry.success.count == 3, "the server still has three stars")

    print("trackers and reflection")
    try day.press("Ran No")
    try day.enter("2.55", into: "Deep work")
    try day.see("At most 1 decimal place")
    try day.enter("2.5", into: "Deep work")
    try day.enter("Slow start, good finish.", into: "Reflection")
    try day.wait("the error to go") { !day.isShowing("At most 1 decimal place") }
    var after = try await stored()
    let deadline = Date().addingTimeInterval(5)
    while after.entry.reflection.isEmpty, Date() < deadline { after = try await stored() }
    let values = Dictionary(uniqueKeysWithValues: after.trackers.map { ($0.name, after.values[$0.id]) })
    try check(values["Ran"] == .yesNo(false), "the server stored Ran as No")
    try check(values["Deep work"] == .number("2.5"), "the server stored Deep work as 2.5")
    try check(after.entry.reflection == "Slow start, good finish.", "the server stored the reflection")

    print("other days")
    try day.press("Day before")
    try day.see("Wednesday, 27 January")
    try day.see("Reply to Anika about the contract, P1, serves Open Fieldnote to customers")
    try day.snapshot(to: shots.appending(path: "04-past-day.png"))
    try day.press("Back to today")

    print("the server goes away and comes back")
    try day.see("6 of 14 serve a Goal")
    server.stop()
    try day.press("Ran Yes")
    let bar = "Server unreachable."
    try day.see(bar)
    try day.snapshot(to: shots.appending(path: "05-offline.png"))
    try server.start()
    try day.wait("the bar to go") { !day.isShowing(bar) }
    print("  ok: the bar went away after the restart")

    day.quit()
    server.stop()
    print("PASSED")
    exit(0)
} catch {
    app?.quit()
    server.stop()
    print("FAILED: \(error)")
    exit(1)
}
