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
    /// be starred, and at most three.
    public mutating func toggleStar(_ action: Action) throws(Refused) {
        if let index = success.firstIndex(of: action.id) {
            success.remove(at: index)
            return
        }
        guard action.doDate == date else { throw .notOnThisDay }
        guard success.count < Self.maxSuccess else { throw .threeAlready }
        success.append(action.id)
    }

    public mutating func reflect(_ text: String) { reflection = text }
}
