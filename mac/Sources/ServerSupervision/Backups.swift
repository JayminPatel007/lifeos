import Foundation

/// A file that `scripts/backup.sh` made. Its name says when and why, in the local time of this Mac.
public struct Backup: Equatable, Sendable {
    public enum Reason: Equatable, Sendable {
        case daily, manual, beforeRestore, beforeRelease(String)

        /// As `backup.sh` takes it, and as the name of the file has it.
        public var name: String {
            switch self {
            case .daily: "daily"
            case .manual: "manual"
            case .beforeRestore: "before-restore"
            case .beforeRelease(let version): "before-\(version)"
            }
        }

        init?(name: String) {
            let version = name.trimmingPrefix("before-")
            switch name {
            case "daily": self = .daily
            case "manual": self = .manual
            case "before-restore": self = .beforeRestore
            case _ where version != name && version.first?.isNumber == true: self = .beforeRelease(String(version))
            default: return nil
            }
        }
    }

    public let file: URL, madeAt: Date, reason: Reason

    /// "20261226-091200-daily", as `lifeos backup` names it
    public var id: String { file.deletingPathExtension().lastPathComponent }

    /// nil for a file that LifeOS did not name, and for one that is not finished.
    /// `calendar` has to be Gregorian, as the names are.
    public init?(file: URL, calendar: Calendar) {
        let parts = file.lastPathComponent.split(separator: "-", maxSplits: 2)
        guard parts.count == 3, parts[2].hasSuffix(".dump"), let reason = Reason(name: String(parts[2].dropLast(5))),
            let day = Self.numbers(parts[0], widths: [4, 2, 2]), let clock = Self.numbers(parts[1], widths: [2, 2, 2]),
            clock[0] < 24, clock[1] < 60, clock[2] < 60
        else { return nil }
        // Only the day is checked. After a flight, the hour can be one that the clocks skipped here.
        var time = DateComponents(year: day[0], month: day[1], day: day[2])
        guard time.isValidDate(in: calendar) else { return nil }
        (time.hour, time.minute, time.second) = (clock[0], clock[1], clock[2])
        guard let madeAt = calendar.date(from: time) else { return nil }
        (self.file, self.madeAt, self.reason) = (file, madeAt, reason)
    }

    /// "20261226" is 2026, 12, and 26 with the widths 4, 2, and 2.
    private static func numbers(_ text: Substring, widths: [Int]) -> [Int]? {
        guard text.count == widths.reduce(0, +), text.allSatisfy({ ("0"..."9").contains($0) }) else { return nil }
        var rest = text
        return widths.map { width in
            defer { rest = rest.dropFirst(width) }
            return Int(rest.prefix(width))!
        }
    }

    /// The backups among these files, newest first.
    public static func all(among files: [URL], calendar: Calendar) -> [Backup] {
        files.compactMap { Backup(file: $0, calendar: calendar) }.sorted { $0.madeAt > $1.madeAt }
    }

    /// Those that the menu lists. Any other file can be chosen by hand.
    public static func offered(from newestFirst: [Backup]) -> [Backup] { Array(newestFirst.prefix(10)) }

    /// "today, 09:12", "yesterday, 09:12", or as `time` has it
    public func age(now: Date, calendar: Calendar) -> String {
        if calendar.isDate(madeAt, inSameDayAs: now) { return "today, \(clock(calendar))" }
        if let yesterday = calendar.date(byAdding: .day, value: -1, to: now), calendar.isDate(madeAt, inSameDayAs: yesterday) {
            return "yesterday, \(clock(calendar))"
        }
        return time(now: now, calendar: calendar)
    }

    /// "Fri 26 Dec, 09:12", or "Fri 26 Dec 2025, 09:12" in another year
    public func time(now: Date, calendar: Calendar) -> String {
        let day = text("\(weekday: .abbreviated) \(day: .defaultDigits) \(month: .abbreviated)", calendar)
        let isThisYear = calendar.isDate(madeAt, equalTo: now, toGranularity: .year)
        return "\(day)\(isThisYear ? "" : text(" \(year: .defaultDigits)", calendar)), \(clock(calendar))"
    }

    /// As the list of backups has it, such as "Fri 26 Dec, 09:12, before a restore"
    public func title(now: Date, calendar: Calendar) -> String {
        let why =
            switch reason {
            case .daily, .manual: reason.name
            case .beforeRestore: "before a restore"
            case .beforeRelease(let version): "before \(version)"
            }
        return "\(time(now: now, calendar: calendar)), \(why)"
    }

    private func clock(_ calendar: Calendar) -> String {
        text("\(hour: .twoDigits(clock: .twentyFourHour, hourCycle: .zeroBased)):\(minute: .twoDigits)", calendar)
    }

    private func text(_ format: Date.FormatString, _ calendar: Calendar) -> String {
        madeAt.formatted(
            Date.VerbatimFormatStyle(
                format: format, locale: Locale(identifier: "en_US_POSIX"), timeZone: calendar.timeZone, calendar: calendar))
    }
}

/// Decides when a daily backup is due, and when the lack of one needs the user.
/// The files say what was made, so this only remembers the last try.
public struct BackupSchedule: Sendable {
    static let pause: TimeInterval = 60 * 60, patience: TimeInterval = 3 * 24 * 60 * 60

    /// Why the last try failed. nil when it did not.
    public private(set) var problem: String?
    private var lastTry: Date?

    public init() {}

    /// True when today has no daily backup, and nothing was tried in the last hour. That pause holds after a
    /// success too, so a folder that cannot be read, or a clock that jumps, never fills the disk.
    public func isDue(now: Date, backups: [Backup], calendar: Calendar) -> Bool {
        if let lastTry, (0..<Self.pause).contains(now.timeIntervalSince(lastTry)) { return false }
        return !backups.contains { $0.reason == .daily && calendar.isDate($0.madeAt, inSameDayAs: now) }
    }

    public mutating func made(at now: Date) { (problem, lastTry) = (nil, now) }
    public mutating func failed(_ reason: String, at now: Date) { (problem, lastTry) = (reason, now) }

    /// True when backups fail, and the newest one is more than 3 days old.
    public func needsAttention(now: Date, backups: [Backup]) -> Bool {
        problem != nil && !backups.contains { now.timeIntervalSince($0.madeAt) <= Self.patience }
    }
}

/// A second copy of every backup, in a folder that the user chose, such as on another disk.
/// The folder can be away, so this remembers what was there at the last look.
public struct SecondCopy: Equatable, Sendable {
    static let pause: TimeInterval = 60 * 60

    public let folder: URL
    /// The newest backup that has a copy. nil when none has.
    public private(set) var newest: Backup?
    /// Why the last try did not copy everything. nil when it did.
    public private(set) var problem: String?
    private var lastTry: Date?
    private var newestAtLastTry: Backup?

    public init(folder: URL, newest: Backup? = nil) { (self.folder, self.newest) = (folder, newest) }

    /// The backups without a file of the same name in the folder. The newest is first, because it is worth the most.
    public static func missing(from names: [String], of newestFirst: [Backup]) -> [Backup] {
        let names = Set(names)
        return newestFirst.filter { !names.contains($0.file.lastPathComponent) }
    }

    /// True once for each new backup, and an hour after the last try.
    public func isDue(now: Date, backups newestFirst: [Backup]) -> Bool {
        guard let lastTry, (0..<Self.pause).contains(now.timeIntervalSince(lastTry)) else { return true }
        return newestFirst.first != newestAtLastTry
    }

    public mutating func copied(newest: Backup?, at now: Date, of newestFirst: [Backup]) {
        (self.newest, problem, lastTry, newestAtLastTry) = (newest, nil, now, newestFirst.first)
    }

    /// `newest` is nil when the try could not see what is in the folder.
    public mutating func failed(_ reason: String, newest: Backup?, at now: Date, of newestFirst: [Backup]) {
        copied(newest: newest ?? self.newest, at: now, of: newestFirst)
        problem = reason
    }

    /// "Second copy: today, 09:12", or "Not copied since Mon 21 Dec, 09:12" when newer backups have no copy
    public func title(now: Date, backups newestFirst: [Backup], calendar: Calendar) -> String {
        guard let newest else { return problem == nil ? "Second copy: none yet" : "Not copied yet" }
        let age = newest.age(now: now, calendar: calendar)
        let isBehind = newestFirst.first.map { $0.madeAt > newest.madeAt } ?? false
        return problem != nil && isBehind ? "Not copied since \(age)" : "Second copy: \(age)"
    }
}
