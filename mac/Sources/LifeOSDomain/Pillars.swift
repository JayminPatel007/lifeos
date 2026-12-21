import Foundation

public struct PillarsAndPurpose: Equatable, Sendable {
    public static let maxPillars = 6
    public let purpose: String
    public let pillars: [String]
    public let version: Int64
    public init(purpose: String = "", pillars: [String] = [], version: Int64 = 0) {
        (self.purpose, self.pillars, self.version) = (purpose, pillars, version)
    }

    /// Why each Pillar cannot be saved, by its place.
    public static func problems(in pillars: [String]) -> [Int: String] {
        let names = pillars.map { $0.trimmingCharacters(in: .whitespaces).lowercased() }
        var problems: [Int: String] = [:]
        for (index, name) in names.enumerated() {
            if name.isEmpty {
                problems[index] = "A Pillar is required"
            } else if name.count > 60 {
                problems[index] = "Longer than 60 characters"
            } else if names[..<index].contains(name) {
                problems[index] = "Already a Pillar"
            }
        }
        return problems
    }
}
