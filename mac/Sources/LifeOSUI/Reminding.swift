import LifeOSDomain

/// Reminders, for an app that may give them. The development app and a rehearsal have none, so that a
/// Mac with several LifeOS reminds once, and only of real Actions.
@MainActor public struct Reminding {
    let center: any ReminderCenter, isOn: Bool
    let save: (Bool) -> Void, now: () -> TimeOfDay

    /// `isOn` is what was chosen last, and `save` keeps the next choice.
    public init(center: any ReminderCenter, isOn: Bool, save: @escaping (Bool) -> Void, now: @escaping () -> TimeOfDay) {
        (self.center, self.isOn, self.save, self.now) = (center, isOn, save, now)
    }
}
