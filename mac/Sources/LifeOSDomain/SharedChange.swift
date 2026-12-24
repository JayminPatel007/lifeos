/// One change that several Actions get at once.
public enum SharedChange: Equatable, Sendable { case move(to: Day), complete(on: Day), drop(on: Day) }

/// What a shared change took from one Action, so that it can be taken back.
public struct ActionBefore: Equatable, Sendable {
    public enum Was: Equatable, Sendable {
        /// It was moved from this Do Date.
        case on(Day)
        /// It was completed or dropped, and was this before.
        case open, done(on: Day), dropped(on: Day)
    }
    public let id: RecordID<Action>
    public let was: Was
    /// The place of the star that it lost, among the success Actions of the day it left. 0 is the first.
    public let star: Int?
    public init(_ id: RecordID<Action>, _ was: Was, star: Int? = nil) { (self.id, self.was, self.star) = (id, was, star) }
}

extension LifeData {
    /// Which of `ids` can get `change`, in that order, and which stay because their Routine has another Action
    /// on that day. What is over already, what is there already, and what a Routine will bring are in neither.
    public func split(_ ids: [RecordID<Action>], by change: SharedChange) -> (go: [Action], stay: [Action]) {
        let chosen = ids.compactMap { id in actions.first { $0.id == id && !$0.isExpected } }
        switch change {
        // On a past day, one that was done later was still open.
        case .complete(let day): return (chosen.filter { !$0.isDropped && !$0.isDone(by: day) }, [])
        case .drop: return (chosen.filter(\.isOpen), [])
        case .move(let day):
            func routine(of action: Action) -> RecordID<Routine>? {
                if case .routine(let id) = action.link { id } else { nil }
            }
            var taken = Set(actions.filter { $0.doDate == day && !$0.isDropped && !$0.isExpected }.compactMap(routine))
            var go: [Action] = [], stay: [Action] = []
            for action in chosen where action.isOpen && action.doDate != day {
                let hasRoom = routine(of: action).map { taken.insert($0).inserted } ?? true
                if hasRoom { go.append(action) } else { stay.append(action) }
            }
            return (go, stay)
        }
    }
}
