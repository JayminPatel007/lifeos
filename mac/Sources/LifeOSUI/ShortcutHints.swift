import AppKit
import SwiftUI

/// The keys for something that was just done with the mouse.
struct ShortcutHint: Equatable {
    /// How long it shows, and how long the same one then stays away, in seconds.
    static let shows = 4.0, pause = 600.0
    let text: String
}

extension AppStore {
    /// A control calls this in its own action, with the command whose keys do the same. Without a click just now,
    /// nothing shows. The last event is an old one when VoiceOver presses, so its age counts too.
    func didByHand(
        _ id: PaletteCommand.ID, event: NSEvent? = NSApplication.shared.currentEvent, now: TimeInterval = ProcessInfo.processInfo.systemUptime
    ) {
        guard let event, [.leftMouseDown, .leftMouseUp].contains(event.type), now - event.timestamp < 1 else { return }
        teach(id, now: now)
    }
    /// For a field that got the keyboard. A button can also have put it there, and that is something else.
    func didClickInto(_ id: PaletteCommand.ID) {
        guard let event = NSApplication.shared.currentEvent, [.leftMouseDown, .leftMouseUp].contains(event.type),
            let editor = event.window?.firstResponder as? NSTextView, let field = editor.delegate as? NSView,
            field.convert(field.bounds, to: nil).contains(event.locationInWindow)
        else { return }
        didByHand(id, event: event)
    }
}

/// It takes no clicks, and is clear of **Undo**, which is at the bottom.
struct ShortcutHintBar: View {
    @Environment(\.theme) private var theme
    let hint: ShortcutHint
    var body: some View {
        Text(hint.text).type(13.5, 550).fixedSize().padding(.horizontal, 14).frame(height: 34)
            .background(theme.panel, in: .rect(cornerRadius: 10))
            .overlay { RoundedRectangle(cornerRadius: 10).strokeBorder(theme.text3, lineWidth: 1) }
            .frame(maxWidth: .infinity, alignment: .top).padding(.top, 56)
            .allowsHitTesting(false)
    }
}
