/// What tells you that the time of an Action has come.
public struct Reminder: Equatable, Sendable {
    public let action: RecordID<Action>, title: Title, day: Day, time: TimeOfDay

    /// The reminders to have for `actions`, soonest first: one for each that has a time that is still
    /// to come, unless it waits for someone else. macOS keeps a limited number, so later ones come in as these pass.
    public static func all(for actions: [Action], today: Day, now: TimeOfDay, atMost limit: Int = 60) -> [Reminder] {
        let coming = actions.compactMap { action -> Reminder? in
            guard action.isOpen, !action.isWaiting, !action.isExpected, let time = action.time,
                (today, now) < (action.doDate, time)
            else { return nil }
            return Reminder(action: action.id, title: action.title, day: action.doDate, time: time)
        }
        return Array(coming.sorted { ($0.day, $0.time) < ($1.day, $1.time) }.prefix(limit))
    }
}

/// Shows reminders at their time, also while the app is closed.
@MainActor public protocol ReminderCenter {
    /// Whether the person lets LifeOS remind them. Asks them the first time.
    func isAllowed() async -> Bool
    /// Has these and no others from now on.
    func replace(with reminders: [Reminder]) async
}
