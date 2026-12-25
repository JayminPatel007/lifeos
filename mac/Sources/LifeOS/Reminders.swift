import Foundation
import LifeOSDomain
@preconcurrency import UserNotifications

/// The notifications of macOS. Asking for them crashes a program without a bundle, so only
/// `Installed.reminds` makes one.
@MainActor final class NotificationReminders: NSObject, ReminderCenter, UNUserNotificationCenterDelegate {
    private let center = UNUserNotificationCenter.current()

    override init() {
        super.init()
        center.delegate = self
    }

    func isAllowed() async -> Bool { (try? await center.requestAuthorization(options: [.alert, .sound])) ?? false }

    func replace(with reminders: [Reminder]) async {
        center.removeAllPendingNotificationRequests()
        for reminder in reminders {
            let content = UNMutableNotificationContent()
            (content.title, content.body, content.sound) = (reminder.title.text, "At \(reminder.time.text)", .default)
            // Without a time zone, so that 15:30 is 15:30 wherever the Mac is.
            let time = DateComponents(
                year: reminder.day.year, month: reminder.day.month, day: reminder.day.dayOfMonth,
                hour: reminder.time.hour, minute: reminder.time.minute)
            let request = UNNotificationRequest(
                identifier: reminder.action.text, content: content,
                trigger: UNCalendarNotificationTrigger(dateMatching: time, repeats: false))
            try? await center.add(request)
        }
    }

    /// Without this, macOS shows nothing while LifeOS is in front.
    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification
    ) async -> UNNotificationPresentationOptions { [.banner, .list, .sound] }
}

/// Writes the reminders to a file in place of giving them, for scenarios.
struct ReminderFile: ReminderCenter {
    let file: URL
    func isAllowed() async -> Bool { true }
    func replace(with reminders: [Reminder]) async {
        let lines = reminders.map { "\($0.day.iso) \($0.time.text) \($0.title.text)\n" }
        try? lines.joined().write(to: file, atomically: true, encoding: .utf8)
    }
}
