import Foundation

/// A record with free text that a person writes over time, such as a review.
public protocol Written: Equatable, Sendable {
    associatedtype Key: Hashable, Sendable
    /// Which day, week, DuoCycle, or year it is for.
    var key: Key { get }
    var version: Int64 { get }
    var texts: [String] { get }
    /// Does nothing when the record is read-only.
    mutating func write(_ texts: [String])
}

extension DailyEntry: Written {
    public var key: Day { date }
    public var texts: [String] { [reflection] }
    public mutating func write(_ texts: [String]) { reflect(texts[0]) }
}

extension WeeklyReview: Written {
    public var key: Day { week }
    public var texts: [String] { [notes] }
    public mutating func write(_ texts: [String]) { write(texts[0]) }
}

extension DuoCycleReview: Written {
    public var key: RecordID<DuoCycle> { cycle }
    public var texts: [String] { [notes] }
    public mutating func write(_ texts: [String]) { write(texts[0]) }
}

extension AnnualReview: Written {
    public var key: Int { year }
    public var texts: [String] { [highlights, lessons, nextFocus] }
    public mutating func write(_ texts: [String]) {
        if !isComplete { (highlights, lessons, nextFocus) = (texts[0], texts[1], texts[2]) }
    }
}

/// What is typed and not saved, for every record it was typed in. Text stays
/// here until it is stored, whichever screen is open by then.
public struct Drafts<Record: Written>: Equatable, Sendable {
    private struct Draft: Equatable, Sendable {
        var record: Record
        /// The stored text that this one replaces.
        var began: [String]
        /// A save was refused or did not arrive, and none has worked since.
        var isHeldUp = false
    }
    private var drafts: [Record.Key: Draft] = [:]

    public init() {}

    /// `stored` with what is typed in it.
    public func current(_ stored: Record) -> Record { drafts[stored.key]?.record ?? stored }

    public mutating func type(_ typed: Record, over stored: Record) {
        let before = drafts[stored.key]
        drafts[stored.key] =
            typed.texts == stored.texts
            ? nil : Draft(record: typed, began: before?.began ?? stored.texts, isHeldUp: before?.isHeldUp ?? false)
    }

    /// The record to save, or `nil` when nothing in it waits. The server trims text too.
    public func unsaved(_ key: Record.Key) -> Record? {
        guard let draft = drafts[key], trimmed(draft.record.texts) != trimmed(draft.began) else { return nil }
        var record = draft.record
        record.write(trimmed(record.texts))
        return record
    }
    public mutating func couldNotSave(_ key: Record.Key) { drafts[key]?.isHeldUp = true }
    /// Whether something in it waits although a person did what saves it. Other text saves by itself in time.
    public func isHeldUp(_ key: Record.Key) -> Bool { unsaved(key) != nil && drafts[key]?.isHeldUp == true }
    public var unsavedKeys: [Record.Key] { drafts.keys.filter { unsaved($0) != nil } }

    /// Forgets what was saved, and moves what was typed since onto what the server `stored`.
    /// Without that, the next save would have the version before this one, and be refused.
    public mutating func didSave(_ saved: Record, as stored: Record) {
        guard let draft = drafts[saved.key] else { return }
        if trimmed(draft.record.texts) == trimmed(saved.texts) {
            drafts[saved.key] = nil
        } else {
            drafts[saved.key]?.began = stored.texts
            drafts[saved.key]?.isHeldUp = false
            refresh(stored)
        }
    }

    /// Moves what is typed onto a newer `stored`. When someone else has changed
    /// the same text, or closed the record, the draft keeps its old version. The
    /// server then refuses to save it over theirs.
    public mutating func refresh(_ stored: Record) {
        guard let draft = drafts[stored.key], draft.began == stored.texts else { return }
        var next = stored
        next.write(draft.record.texts)
        if next.texts == draft.record.texts { drafts[stored.key]?.record = next }
    }

    /// Takes `stored`, and gives up what is typed only where the two conflict.
    public mutating func accept(_ stored: Record) {
        refresh(stored)
        if drafts[stored.key]?.record.version != stored.version { drafts[stored.key] = nil }
    }

    private func trimmed(_ texts: [String]) -> [String] {
        texts.map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
    }
}
