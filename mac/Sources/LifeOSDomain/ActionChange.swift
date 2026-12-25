/// One change to an Action.
public enum ActionChange: Equatable, Sendable {
    case complete(on: Day), drop(on: Day)
    /// Makes a done or dropped Action open again.
    case reopen
    case move(to: Day)
    case rename(Title), prioritize(Priority)
    /// Without a time, clears it.
    case setTime(TimeOfDay?)
    /// An empty one clears it.
    case setNote(String)
    /// Without a day, clears it.
    case setDeadline(Day?)
    /// Says whom it is about, or nobody.
    case setPerson(RecordID<Person>?)
    /// Waits for someone else since a day, or no longer.
    case wait(since: Day?)
    /// `nil` unlinks the Action.
    case link(RecordID<Project>?)
    /// Puts a NeuroBit to use, or none.
    case use(RecordID<NeuroBit>?)
    case toggle(RecordID<Topic>)

    /// The changes that bring back `action` as it is now, in order. None when this
    /// one changes nothing, and for a Routine's link, which nobody can choose.
    public func undone(for action: Action) -> [ActionChange] {
        // Only an open Action can be dropped or get a later day.
        let asEnded: [ActionChange] =
            if let day = action.completedOn { [.complete(on: day)] } else if let day = action.droppedOn {
                [.drop(on: day)]
            } else { [] }
        let back: ActionChange
        let isChanged: Bool
        switch self {
        case .complete(let day): return action.isDone(by: day) ? [] : [.reopen] + asEnded
        case .drop: (back, isChanged) = (.reopen, action.isOpen)
        case .reopen: return asEnded
        case .move(let day): (back, isChanged) = (.move(to: action.doDate), day != action.doDate)
        case .rename(let title): (back, isChanged) = (.rename(action.title), title != action.title)
        case .prioritize(let priority): (back, isChanged) = (.prioritize(action.priority), priority != action.priority)
        case .setTime(let time): (back, isChanged) = (.setTime(action.time), time != action.time)
        case .setNote(let note): (back, isChanged) = (.setNote(action.note), note != action.note)
        case .setDeadline(let day): (back, isChanged) = (.setDeadline(action.deadline), day != action.deadline)
        case .setPerson(let person): (back, isChanged) = (.setPerson(action.person), person != action.person)
        case .wait(let day): (back, isChanged) = (.wait(since: action.waitingSince), day != action.waitingSince)
        case .link(let project):
            switch action.link {
            case .none: (back, isChanged) = (.link(nil), project != nil)
            case .project(let current): (back, isChanged) = (.link(current), project != current)
            case .routine: return []
            }
        case .use(let bit): (back, isChanged) = (.use(action.neuroBit), bit != action.neuroBit)
        case .toggle: return [self]
        }
        return isChanged ? [back] : []
    }

    /// Whether an Action leaves its day by this.
    public var leavesDay: Bool {
        switch self {
        case .move, .drop: true
        default: false
        }
    }
    /// Whether `action` can lose its star by this. A day before `today` keeps it.
    public func canTakeStar(of action: Action, today: Day) -> Bool { leavesDay && action.doDate >= today }
}

extension ActionRepository {
    public func apply(_ change: ActionChange, to action: Action, today: Day) async throws(ServerRefusal) {
        switch change {
        case .complete(let day): try await complete(action.id, on: day)
        case .drop(let day): try await drop(action.id, on: day)
        case .reopen: try await reopen(action.id)
        case .move(let day): try await reschedule(action.id, to: day, today: today)
        case .rename(let title): try await rename(action.id, to: title)
        case .prioritize(let priority): try await prioritize(action.id, priority)
        case .setTime(let time): try await setTime(time, of: action.id)
        case .setNote(let note): try await setNote(note, of: action.id)
        case .setDeadline(let day): try await setDeadline(day, of: action.id)
        case .setPerson(let person): try await setPerson(person, of: action.id)
        case .wait(let day): try await wait(action.id, since: day)
        case .link(let project): try await link(action.id, to: project)
        case .use(let bit): try await use(bit, for: action.id)
        case .toggle(let topic): try await setTopics(action.topics.toggling(topic), of: action.id)
        }
    }
}

extension [RecordID<Topic>] {
    public func toggling(_ topic: RecordID<Topic>) -> Self {
        contains(topic) ? filter { $0 != topic } : self + [topic]
    }
}
