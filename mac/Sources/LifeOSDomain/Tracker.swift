import Foundation

public enum TrackedValue: Equatable, Sendable {
    /// Exact decimal text, such as "7.5".
    case number(String)
    case scale(Int)
    case yesNo(Bool)
}

public struct Tracker: Identifiable, Equatable, Sendable {
    public enum Kind: Equatable, Sendable {
        case number(unit: String, decimals: Int)
        case scale
        case yesNo
    }

    public enum Invalid: Error, Equatable {
        case notANumber
        case tooManyDecimals(allowed: Int)
        public var reason: String {
            switch self {
            case .notANumber: "Not a number"
            case .tooManyDecimals(0): "Whole numbers only"
            case .tooManyDecimals(1): "At most 1 decimal place"
            case .tooManyDecimals(let allowed): "At most \(allowed) decimal places"
            }
        }
    }

    public let id: RecordID<Tracker>
    public let name: String
    public let kind: Kind

    public init(id: RecordID<Tracker>, name: String, kind: Kind) {
        (self.id, self.name, self.kind) = (id, name, kind)
    }

    /// Reads what was typed into a Number Tracker. `nil` when it is blank.
    public static func number(from raw: String, decimals: Int) throws(Invalid) -> TrackedValue? {
        let text = raw.trimmingCharacters(in: .whitespaces)
        if text.isEmpty { return nil }
        guard text.wholeMatch(of: /-?\d{1,9}(\.\d+)?/) != nil else { throw .notANumber }
        let places = text.split(separator: ".").dropFirst().first?.count ?? 0
        guard places <= decimals else { throw .tooManyDecimals(allowed: decimals) }
        return .number(text)
    }
}
