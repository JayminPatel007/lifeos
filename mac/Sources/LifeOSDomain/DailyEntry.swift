/// What would make one day a success, and how the day went. One per date.
public struct DailyEntry: Equatable, Sendable {
    public static let maxSuccess = 3

    public enum Refused: Error, Equatable { case threeAlready, notOnThisDay }

    public let date: Day
    /// In the order they were starred.
    public private(set) var success: [RecordID<Action>]
    public private(set) var reflection: String
    /// The version the server stored. The server refuses a save over a newer one.
    public let version: Int64

    public init(date: Day, success: [RecordID<Action>] = [], reflection: String = "", version: Int64 = 0) {
        (self.date, self.success, self.reflection, self.version) = (date, success, reflection, version)
    }

    public func isStarred(_ id: RecordID<Action>) -> Bool { success.contains(id) }

    /// Stars `action`, or removes its star. Only an Action of this day can
    /// be starred, and at most three. The day may still be to come. What a
    /// Routine will bring is not there yet, so it has to wait.
    public mutating func toggleStar(_ action: Action) throws(Refused) {
        if let index = success.firstIndex(of: action.id) {
            success.remove(at: index)
            return
        }
        guard action.isOn(date), !action.isExpected else { throw .notOnThisDay }
        guard success.count < Self.maxSuccess else { throw .threeAlready }
        success.append(action.id)
    }

    /// Makes `action` starred or not, as it was in `earlier`, and in the place it had there.
    /// Without room for a fourth star, it changes nothing.
    public mutating func restoreStar(of action: RecordID<Action>, from earlier: DailyEntry) {
        guard let place = earlier.success.firstIndex(of: action) else { return success.removeAll { $0 == action } }
        guard !isStarred(action), success.count < Self.maxSuccess else { return }
        success.insert(action, at: min(place, success.count))
    }

    public mutating func reflect(_ text: String) { reflection = text }
}
