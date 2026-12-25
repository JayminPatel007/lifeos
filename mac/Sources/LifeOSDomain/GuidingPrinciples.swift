/// The page of what you live by. The app has one.
public struct GuidingPrinciples: Equatable, Sendable {
    public let text: String
    public let version: Int64
    public init(text: String = "", version: Int64 = 0) { (self.text, self.version) = (text, version) }

    public var isEmpty: Bool { text.isEmpty }
}
