/// What is typed in the menu of an Action and not saved yet.
public struct ActionDraft: Equatable, Sendable {
    /// `nil` while the field shows what is stored.
    public var title: String?, time: String?

    public init(title: String? = nil, time: String? = nil) { (self.title, self.time) = (title, time) }

    /// What saves the text, in order. Text that is no title or no time waits to be corrected.
    public func changes(to action: Action) -> [ActionChange] {
        var changes: [ActionChange] = []
        if let title, let new = try? Title(title), new != action.title { changes.append(.rename(new)) }
        if let time, Self.isTime(time), TimeOfDay(written: time) != action.time {
            changes.append(.setTime(TimeOfDay(written: time)))
        }
        return changes
    }

    /// The text that `action` does not have yet, or `nil`. An empty title was only cleared, so it is nothing to keep.
    public func unsaved(in action: Action) -> ActionDraft? {
        let left = ActionDraft(
            title: title.flatMap { text in
                text.allSatisfy(\.isWhitespace) || (try? Title(text)) == action.title ? nil : text
            },
            time: time.flatMap { text in Self.isTime(text) && TimeOfDay(written: text) == action.time ? nil : text })
        return left == ActionDraft() ? nil : left
    }

    /// Whether `text` can be saved as a time. An empty one clears it.
    public static func isTime(_ text: String) -> Bool { text.allSatisfy(\.isWhitespace) || TimeOfDay(written: text) != nil }
}
