import Foundation

/// What is typed in the menu of an Action and not saved yet.
public struct ActionDraft: Equatable, Sendable {
    public enum Field: String, CaseIterable, Sendable {
        case title = "Title", note = "Note", time = "Time"

        /// What the field shows while nothing is typed in it.
        public func text(of action: Action) -> String {
            switch self {
            case .title: action.title.text
            case .note: action.note
            case .time: action.time?.text ?? ""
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

    /// What saves the text, in order. Text that is no title or no time waits to be corrected.
    public func changes(to action: Action) -> [ActionChange] {
        fields.compactMap { field in change(in: field).flatMap { $0.undone(for: action).isEmpty ? nil : $0 } }
    }

    /// The text that `action` does not have yet, or `nil`. An empty title was only cleared, so it is nothing to keep.
    public func unsaved(in action: Action) -> ActionDraft? {
        let left = texts.filter { field, text in
            if field == .title, text.allSatisfy(\.isWhitespace) { return false }
            return change(in: field).map { !$0.undone(for: action).isEmpty } ?? true
        }
        return left.isEmpty ? nil : ActionDraft(left)
    }

    /// What saves the text of `field`. `nil` when it cannot be saved.
    private func change(in field: Field) -> ActionChange? {
        guard let text = texts[field] else { return nil }
        switch field {
        case .title: return (try? Title(text)).map(ActionChange.rename)
        case .note: return .setNote(text.trimmingCharacters(in: .whitespacesAndNewlines))
        case .time: return Self.isTime(text) ? .setTime(TimeOfDay(written: text)) : nil
        }
    }

    /// Whether `text` can be saved as a time. An empty one clears it.
    public static func isTime(_ text: String) -> Bool { text.allSatisfy(\.isWhitespace) || TimeOfDay(written: text) != nil }
}
