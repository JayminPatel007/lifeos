import Foundation
import Testing

@testable import ServerSupervision

/// The clocks there go forward on 28 March 2027 at 02:00, and back on 31 October 2027 at 03:00.
private let berlin = {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = TimeZone(identifier: "Europe/Berlin")!
    return calendar
}()

private func time(_ iso: String) -> Date { try! Date(iso, strategy: .iso8601) }
private func backup(_ name: String) -> Backup? {
    Backup(file: URL(fileURLWithPath: "/backups/\(name)"), calendar: berlin)
}
private func backups(_ names: String...) -> [Backup] { names.map { backup($0)! } }

@Suite struct BackupTests {
    @Test(arguments: [
        ("20261226-091200-daily.dump", Backup.Reason.daily),
        ("20261226-091200-manual.dump", .manual),
        ("20261226-091200-before-restore.dump", .beforeRestore),
        ("20261226-091200-before-1.7.0.dump", .beforeRelease("1.7.0")),
        ("20261226-091200-before-0.0.0-20261226.010934.dump", .beforeRelease("0.0.0-20261226.010934")),
    ])
    func aNameSaysWhenAndWhy(name: String, reason: Backup.Reason) throws {
        let backup = try #require(backup(name))
        #expect(backup.reason == reason)
        #expect(backup.madeAt == time("2026-12-26T09:12:00+01:00"))
        #expect(name == "20261226-091200-\(reason.name).dump")
        #expect(name == "\(backup.id).dump")
    }

    @Test(arguments: [
        "before-reset.dump", "20261226-091200-daily.dump.part", "20261226-091200-daily", "20261226-091200.dump",
        "20261226-091200-.dump", "20261226-091200-before-.dump", "20261226-091200-before-lunch.dump",
        "20261226-091200-weekly.dump", "20261326-091200-daily.dump", "20260229-091200-daily.dump",
        "20261226-241200-daily.dump", "2026126-091200-daily.dump", "my 20261226-091200-daily.dump", ".DS_Store",
    ])
    func aNameThatLifeOSDidNotWriteIsNoBackup(name: String) { #expect(backup(name) == nil) }

    @Test func aTimeThatTheClocksSkippedIsStillABackup() {
        #expect(backup("20270328-023000-daily.dump") != nil)
    }

    @Test(arguments: [
        ("20261226-000500-daily.dump", "today, 00:05"), ("20261225-235900-manual.dump", "yesterday, 23:59"),
        ("20261218-091200-daily.dump", "Fri 18 Dec, 09:12"), ("20260902-141200-daily.dump", "Wed 2 Sep, 14:12"),
        ("20251226-091200-daily.dump", "Fri 26 Dec 2025, 09:12"),
    ])
    func itsAgeIsInWords(name: String, words: String) throws {
        #expect(try #require(backup(name)).age(now: time("2026-12-26T10:00:00+01:00"), calendar: berlin) == words)
    }

    @Test(arguments: [
        ("20261226-091200-daily.dump", "Sat 26 Dec, 09:12, daily"), ("20261225-235900-manual.dump", "Fri 25 Dec, 23:59, manual"),
        ("20260902-141200-before-restore.dump", "Wed 2 Sep, 14:12, before a restore"),
        ("20251226-000500-before-1.7.0.dump", "Fri 26 Dec 2025, 00:05, before 1.7.0"),
    ])
    func theListSaysWhenAndWhy(name: String, words: String) throws {
        #expect(try #require(backup(name)).title(now: time("2026-12-26T10:00:00+01:00"), calendar: berlin) == words)
    }

    @Test func theNewestIsFirstAndOtherFilesAreLeftOut() {
        let names = [
            "20261224-091200-before-1.7.0.dump", ".DS_Store", "20261226-091200-manual.dump", "before-reset.dump",
            "20261226-091159-daily.dump", "20261226-101500-before-restore.dump.part", "20251231-235959-before-restore.dump",
        ]
        let files = names.map { URL(fileURLWithPath: "/backups/\($0)") }
        #expect(
            Backup.all(among: files, calendar: berlin).map(\.file.lastPathComponent) == [
                "20261226-091200-manual.dump", "20261226-091159-daily.dump", "20261224-091200-before-1.7.0.dump",
                "20251231-235959-before-restore.dump",
            ])
    }

    @Test func theMenuOffersTheTenNewest() {
        let days = (1...12).map { "202612\($0 < 10 ? "0" : "")\($0)-091200-daily.dump" }
        let files = days.shuffled().map { URL(fileURLWithPath: "/backups/\($0)") }
        let offered = Backup.offered(from: Backup.all(among: files, calendar: berlin))
        #expect(offered.map(\.file.lastPathComponent) == Array(days.reversed().prefix(10)))
        #expect(Backup.offered(from: backups("20261226-091200-daily.dump")).count == 1)
        #expect(Backup.offered(from: []).isEmpty)
    }
}

@Suite struct BackupScheduleTests {
    private let morning = time("2026-12-26T09:12:00+01:00")
    private func isDue(_ now: Date, _ backups: [Backup], after schedule: BackupSchedule = .init()) -> Bool {
        schedule.isDue(now: now, backups: backups, calendar: berlin)
    }

    @Test func aDayWithoutADailyBackupNeedsOne() {
        #expect(isDue(morning, []))
        #expect(isDue(morning, backups("20261225-091200-daily.dump")))
        #expect(isDue(morning, backups("20261226-080000-manual.dump", "20261226-081500-before-1.7.0.dump")))
        #expect(!isDue(morning, backups("20261225-091200-daily.dump", "20261226-000100-daily.dump")))
    }

    @Test func aWeekOffNeedsOneBackup() {
        let before = backups("20261219-091200-daily.dump")
        #expect(isDue(morning, before))
        #expect(!isDue(morning.addingTimeInterval(7200), before + backups("20261226-091200-daily.dump")))
    }

    @Test func theNextOneIsDueAtMidnight() {
        let today = backups("20261226-091200-daily.dump")
        #expect(!isDue(time("2026-12-26T23:59:59+01:00"), today))
        #expect(isDue(time("2026-12-27T00:00:00+01:00"), today))
    }

    @Test func aDayOf23Or25HoursNeedsOne() {
        let spring = backups("20270328-000000-daily.dump"), autumn = backups("20271031-000000-daily.dump")
        #expect(!isDue(time("2027-03-28T23:59:59+02:00"), spring))
        #expect(isDue(time("2027-03-29T00:00:00+02:00"), spring))
        #expect(!isDue(time("2027-10-31T23:59:59+01:00"), autumn))
        #expect(isDue(time("2027-11-01T00:00:00+01:00"), autumn))
    }

    @Test func aFailureIsTriedAgainAnHourLater() {
        var schedule = BackupSchedule()
        schedule.failed("Docker is not running", at: morning)
        #expect(schedule.problem == "Docker is not running")
        #expect(!isDue(morning, [], after: schedule))
        #expect(!isDue(morning.addingTimeInterval(3599), [], after: schedule))
        #expect(isDue(morning.addingTimeInterval(3600), [], after: schedule))
        schedule.made(at: morning.addingTimeInterval(3600))
        #expect(schedule.problem == nil)
    }

    @Test func aBackupThatIsNotFoundAgainIsNotRepeatedAtOnce() {
        var schedule = BackupSchedule()
        schedule.made(at: morning)
        #expect(!isDue(morning.addingTimeInterval(2), [], after: schedule))
    }

    @Test func aClockThatWasSetBackDoesNotStopTheBackups() {
        var schedule = BackupSchedule()
        schedule.failed("no", at: morning)
        #expect(isDue(morning.addingTimeInterval(-86_400), [], after: schedule))
    }

    @Test func onlyAFailureWithoutARecentBackupNeedsAttention() {
        let old = backups("20261223-091159-daily.dump"), recent = backups("20261223-091200-manual.dump")
        var schedule = BackupSchedule()
        #expect(!schedule.needsAttention(now: morning, backups: old))
        schedule.failed("no", at: morning)
        #expect(schedule.needsAttention(now: morning, backups: old))
        #expect(schedule.needsAttention(now: morning, backups: []))
        #expect(!schedule.needsAttention(now: morning, backups: recent))
    }
}

@Suite struct SecondCopyTests {
    private let morning = time("2026-12-26T09:12:00+01:00")
    private let three = backups("20261226-091200-daily.dump", "20261225-091200-daily.dump", "20261221-091200-manual.dump")
    private func title(_ copy: SecondCopy) -> String { copy.title(now: morning, backups: three, calendar: berlin) }

    @Test func theFolderLacksWhatHasNoFileOfThatNameThere() {
        func missing(_ names: String...) -> [Backup] { SecondCopy.missing(from: names, of: three) }
        #expect(missing() == three)
        #expect(missing("20261225-091200-daily.dump", "holiday.jpg") == [three[0], three[2]])
        #expect(missing("20261221-091200-manual.dump", "20261225-091200-daily.dump", "20261226-091200-daily.dump") == [])
    }

    @Test func aHalfWrittenCopyIsMissing() {
        let names = ["20261226-091200-daily.dump.part", "20261225-091200-daily.dump", "20261221-091200-manual.dump"]
        #expect(SecondCopy.missing(from: names, of: three) == [three[0]])
    }

    @Test func itCopiesAtOnceAndThenEveryHour() {
        var copy = SecondCopy(folder: URL(fileURLWithPath: "/disk"))
        #expect(copy.isDue(now: morning, backups: three))
        copy.copied(newest: three[0], at: morning, of: three)
        #expect(!copy.isDue(now: morning.addingTimeInterval(3599), backups: three))
        #expect(copy.isDue(now: morning.addingTimeInterval(3600), backups: three))
        #expect(copy.isDue(now: morning.addingTimeInterval(-60), backups: three))
    }

    @Test func aNewBackupIsCopiedAtOnceAndTriedOnlyOnce() {
        var copy = SecondCopy(folder: URL(fileURLWithPath: "/disk"))
        copy.failed("away", newest: nil, at: morning, of: Array(three.dropFirst()))
        #expect(copy.isDue(now: morning.addingTimeInterval(2), backups: three))
        copy.failed("away", newest: nil, at: morning.addingTimeInterval(2), of: three)
        #expect(!copy.isDue(now: morning.addingTimeInterval(4), backups: three))
    }

    @Test func theMenuSaysHowNewTheCopiesAre() {
        var copy = SecondCopy(folder: URL(fileURLWithPath: "/disk"))
        #expect(title(copy) == "Second copy: none yet")
        copy.failed("away", newest: nil, at: morning, of: three)
        #expect(title(copy) == "Not copied yet")
        copy.copied(newest: three[2], at: morning, of: [three[2]])
        #expect(title(copy) == "Second copy: Mon 21 Dec, 09:12")
        copy.failed("away", newest: nil, at: morning, of: three)
        #expect(title(copy) == "Not copied since Mon 21 Dec, 09:12")
        copy.failed("full", newest: three[1], at: morning, of: three)
        #expect(title(copy) == "Not copied since yesterday, 09:12")
        copy.copied(newest: three[0], at: morning, of: three)
        #expect(title(copy) == "Second copy: today, 09:12")
        #expect(copy.problem == nil)
    }

    @Test func aFolderThatIsAwayButLacksNothingIsNotBehind() {
        var copy = SecondCopy(folder: URL(fileURLWithPath: "/disk"), newest: three[0])
        copy.failed("away", newest: nil, at: morning, of: three)
        #expect(title(copy) == "Second copy: today, 09:12")
        #expect(copy.problem == "away")
    }
}
