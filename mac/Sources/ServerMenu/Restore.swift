import AppKit
import ServerSupervision

/// How a restore ended, for whoever asked for it.
enum Restored {
    /// `before` is the backup of how it was until then.
    case back(before: Backup)
    /// The user chose Cancel, or Go back when the app asked about unsaved text. Nothing changed.
    case cancelled
    /// `reason` says what to do. The data has not changed.
    case failed(_ reason: String)
}

/// An alert in a window of its own. `runModal()` would turn off the menu, and hold up the work of this program.
@MainActor final class Question: NSObject {
    private let alert: NSAlert
    private var answered: CheckedContinuation<Int, Never>?

    init(_ alert: NSAlert) { self.alert = alert }

    /// The number of the button that was pressed. Return, Escape, and cancelling the task press the first one.
    func ask() async -> Int {
        for (number, button) in alert.buttons.enumerated() {
            (button.tag, button.target, button.action) = (number, self, #selector(press))
        }
        // AppKit gives a button one key, and gives Cancel only Escape.
        alert.buttons[0].keyEquivalent = "\r"
        let escape = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [alert] event in
            guard event.keyCode == 53, event.window == alert.window else { return event }
            alert.buttons[0].performClick(nil)
            return nil
        }
        alert.layout()
        alert.window.level = .modalPanel
        alert.window.center()
        NSApp.activate()
        alert.window.makeKeyAndOrderFront(nil)
        // LifeOS is most likely not in front when lifeos or Raycast asks.
        alert.window.orderFrontRegardless()
        defer {
            alert.window.orderOut(nil)
            escape.map(NSEvent.removeMonitor)
        }
        return await withTaskCancellationHandler {
            await withCheckedContinuation { answered = $0 }
        } onCancel: {
            Task { @MainActor in self.press(self.alert.buttons[0]) }
        }
    }

    @objc private func press(_ button: NSButton) {
        answered?.resume(returning: button.tag)
        answered = nil
    }
}

/// The LifeOS app that this program is inside of, as far as it is open.
@MainActor struct OpenApp {
    enum Closing { case closed, staysOpen, tooSlow }

    private let running: [NSRunningApplication]
    var isOpen: Bool { !running.isEmpty }

    /// By its path, so that a rehearsal never closes the app of prod.
    init(at app: URL) {
        running = NSWorkspace.shared.runningApplications.filter { $0.bundleURL?.path == app.path }
    }

    /// Quits it as ⌘Q does, so it saves what was typed, and asks about what it cannot save.
    func close() async -> Closing {
        @MainActor final class Answer { var isGoBack = false }
        let answer = Answer(), center = DistributedNotificationCenter.default()
        // LifeOS posts this after Go back. macOS does not tell who asked it to quit.
        let observer = center.addObserver(
            forName: Notification.Name("LifeOSStaysOpen"), object: running.first?.bundleIdentifier, queue: .main
        ) { _ in MainActor.assumeIsolated { answer.isGoBack = true } }
        defer { center.removeObserver(observer) }

        running.forEach { $0.terminate() }
        let start = ContinuousClock.now
        var isInFront = false
        while running.contains(where: { !$0.isTerminated }) {
            let waited = ContinuousClock.now - start
            if answer.isGoBack || Task.isCancelled { return .staysOpen }
            if waited > .seconds(60) { return .tooSlow }
            if waited > .seconds(1), !isInFront {
                // It most likely asks something.
                running.forEach { $0.activate(from: .current) }
                isInFront = true
            }
            try? await Task.sleep(for: .milliseconds(50))
        }
        return .closed
    }
}
