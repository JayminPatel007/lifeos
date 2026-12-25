import Foundation

/// What is typed in the menu of an Action and not saved yet.
public struct ActionDraft: Equatable, Sendable {
    public enum Field: String, CaseIterable, Sendable {
        case title = "Title", note = "Note", time = "Time", deadline = "Deadline"

        /// What the field shows while nothing is typed in it.
        public func text(of action: Action) -> String {
            switch self {
            case .title: action.title.text
            case .note: action.note
            case .time: action.time?.text ?? ""
            case .deadline: action.deadline?.shortWithYear ?? ""
            }
        }
    }
    /// Without the fields that show what is stored.
    private var texts: [Field: String]

    public init(_ texts: [Field: String] = [:]) { self.texts = texts }

    public subscript(field: Field) -> String? {
        get { texts[field] }
        set { texts[field] = newValue }
    }
    /// The fields that have text, in the order of the menu.
    public var fields: [Field] { Field.allCases.filter { texts[$0] != nil } }

    /// What saves the text, in order. Text that its field cannot read waits to be corrected.
    public func changes(to action: Action, today: Day) -> [ActionChange] {
        fields.compactMap { field in change(in: field, today: today).flatMap { $0.undone(for: action).isEmpty ? nil : $0 } }
    }

    /// The text that `action` does not have yet, or `nil`. An empty title was only cleared, so it is nothing to keep.
    public func unsaved(in action: Action, today: Day) -> ActionDraft? {
        let left = texts.filter { field, text in
            if field == .title, text.allSatisfy(\.isWhitespace) { return false }
            return change(in: field, today: today).map { !$0.undone(for: action).isEmpty } ?? true
        }
        return left.isEmpty ? nil : ActionDraft(left)
    }

    /// What saves the text of `field`. `nil` when it cannot be saved.
    private func change(in field: Field, today: Day) -> ActionChange? {
        guard let text = texts[field], Self.problem(with: text, in: field, today: today) == nil else { return nil }
        let isEmpty = text.allSatisfy(\.isWhitespace)
        switch field {
        case .title: return (try? Title(text)).map(ActionChange.rename)
        case .note: return .setNote(text.trimmingCharacters(in: .whitespacesAndNewlines))
        case .time: return .setTime(TimeOfDay(written: text))
        case .deadline: return .setDeadline(isEmpty ? nil : try? Day(written: text, today: today))
        }
    }

    /// Why `text` cannot be saved in `field`. An empty time or deadline clears it.
    public static func problem(with text: String, in field: Field, today: Day) -> String? {
        if field != .title, text.allSatisfy(\.isWhitespace) { return nil }
        switch field {
        case .title: return Title.problem(with: text)
        case .note: return nil
        case .time: return TimeOfDay(written: text) == nil ? "Such as 15:30 or 3:30 pm." : nil
        case .deadline:
            do { _ = try Day(written: text, today: today) } catch { return error.reason }
            return nil
        }
    }
}
