/// A backup of everything in LifeOS. It never changes, so it is the same as another with the same values.
public struct Backup: Identifiable, Equatable, Sendable {
    /// Names it to whoever keeps the backups, such as "20261226-091200-daily".
    public let id: String
    /// On the clock of this Mac when it was made.
    public let day: Day, time: TimeOfDay
    /// Why it was made: "daily", "manual", "before a restore", or "before 1.7.0".
    public let reason: String

    /// `reason` is as the name of the file has it, such as "before-restore".
    public init(id: String, day: Day, time: TimeOfDay, reason: String) {
        (self.id, self.day, self.time) = (id, day, time)
        self.reason = reason == "before-restore" ? "before a restore" : reason.replacing("before-", with: "before ", maxReplacements: 1)
    }

    /// "Fri 26 Dec, 09:12", or "Fri 26 Dec 2025, 09:12" in another year
    public func title(today: Day) -> String {
        "\(day.weekdayShort) \(day.year == today.year ? day.short : day.shortWithYear), \(time.text)"
    }
    /// What else a person may type to find it, such as "yesterday" or "December".
    public func alsoFoundBy(today: Day) -> [String] {
        [reason, day.long(today: today)] + (day == today ? ["today"] : day == today.adding(-1) ? ["yesterday"] : [])
    }
}

/// Looks after the backups of an installed LifeOS. The app asks it, because a restore has to close the app.
public protocol BackupKeeper: Sendable {
    /// False for a LifeOS without backups, such as the development one.
    var isThere: Bool { get }
    /// The newest first.
    func backups() async throws(BackupRefusal) -> [Backup]
    /// Backs up everything as it is now.
    func backUp() async throws(BackupRefusal) -> Backup
    /// Asks the user on the screen, and then goes back to the backup. Most often the app is closed before this ends.
    /// Nobody who calls it can answer for the user, so nobody has to ask them first.
    func restore(_ id: Backup.ID) async throws(BackupRefusal) -> Restored
}

public enum Restored: Equatable, Sendable {
    case back
    /// The user did not want it after all. Nothing changed.
    case cancelled
}

/// Why there is no backup, no list, or no restore, in sentences to show.
public struct BackupRefusal: Error, Equatable {
    public let reason: String
    public init(_ reason: String) { self.reason = reason }
}
