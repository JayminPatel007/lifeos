/// One change to an Action.
public enum ActionChange: Equatable, Sendable {
    case complete(on: Day), drop(on: Day)
    /// Makes a done or dropped Action open again.
    case reopen
    case move(to: Day)
    case rename(Title), prioritize(Priority)
    /// Without a time, clears it.
    case setTime(TimeOfDay?)
    /// `nil` unlinks the Action.
    case link(RecordID<Project>?)
    case toggle(RecordID<Topic>)

    /// The change that brings back `action` as it is now. `nil` when this one
    /// changes nothing, and for a Routine's link, which nobody can choose.
    public func undone(for action: Action) -> ActionChange? {
        let back: ActionChange
        let isChanged: Bool
        switch self {
        case .complete: (back, isChanged) = (action.droppedOn.map { .drop(on: $0) } ?? .reopen, !action.isDone)
        case .drop: (back, isChanged) = (.reopen, action.isOpen)
        case .reopen:
            if let day = action.completedOn { return .complete(on: day) }
            return action.droppedOn.map { .drop(on: $0) }
        case .move(let day): (back, isChanged) = (.move(to: action.doDate), day != action.doDate)
        case .rename(let title): (back, isChanged) = (.rename(action.title), title != action.title)
        case .prioritize(let priority): (back, isChanged) = (.prioritize(action.priority), priority != action.priority)
        case .setTime(let time): (back, isChanged) = (.setTime(action.time), time != action.time)
        case .link(let project):
            switch action.link {
            case .none: (back, isChanged) = (.link(nil), project != nil)
            case .project(let current): (back, isChanged) = (.link(current), project != current)
            case .routine: return nil
            }
        case .toggle: return self
        }
        return isChanged ? back : nil
    }

    /// Whether the Action can leave its day by this, and lose its star there.
    public var canLeaveDay: Bool {
        switch self {
        case .move, .drop: true
        default: false
        }
    }
}

extension ActionRepository {
    public func apply(_ change: ActionChange, to action: Action) async throws(ServerRefusal) {
        switch change {
        case .complete(let day): try await complete(action.id, on: day)
        case .drop(let day): try await drop(action.id, on: day)
        case .reopen: try await reopen(action.id)
        case .move(let day): try await reschedule(action.id, to: day)
        case .rename(let title): try await rename(action.id, to: title)
        case .prioritize(let priority): try await prioritize(action.id, priority)
        case .setTime(let time): try await setTime(time, of: action.id)
        case .link(let project): try await link(action.id, to: project)
        case .toggle(let topic): try await setTopics(action.topics.toggling(topic), of: action.id)
        }
    }
}

extension [RecordID<Topic>] {
    public func toggling(_ topic: RecordID<Topic>) -> Self {
        contains(topic) ? filter { $0 != topic } : self + [topic]
    }
}
