import LifeOSDomain
import Testing

private let today = Day(iso: "2026-12-26")!

@Test(arguments: [
    ("2026-12-26", "Sat 26 Dec, 09:05"), ("2026-01-02", "Fri 2 Jan, 09:05"), ("2025-12-31", "Wed 31 Dec 2025, 09:05"),
])
func aBackupIsNamedByItsDayAndTime(_ day: String, _ title: String) {
    let backup = Backup(id: "a", day: Day(iso: day)!, time: TimeOfDay(hour: 9, minute: 5)!, reason: "daily")
    #expect(backup.title(today: today) == title)
}

@Test(arguments: [
    ("daily", "daily"), ("manual", "manual"), ("before-restore", "before a restore"), ("before-1.7.0", "before 1.7.0"),
    ("weekly", "weekly"),
])
func aReasonReadsAsWords(_ name: String, _ reason: String) {
    #expect(Backup(id: "a", day: today, time: TimeOfDay(hour: 9, minute: 5)!, reason: name).reason == reason)
}
