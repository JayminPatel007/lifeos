import AppKit
import LifeOSDomain
import SwiftUI

extension AppStore {
    /// The keys that no focused control has taken. `true` when it was used.
    public func handle(_ event: NSEvent) -> Bool {
        let window = event.window ?? NSApp.windows.first
        let responder = window?.firstResponder
        let isTyping = responder is NSText
        // A text field passes Tab on by itself.
        let isInField = (responder as? NSText)?.isFieldEditor ?? false
        let isOnList = responder is ListStop.KeyView || responder === window || responder === window?.contentView
        let isPlain = event.modifierFlags.intersection([.command, .option, .control]).isEmpty
        if isAskingToDiscard, event.modifierFlags.intersection([.command, .option, .control]) == .command,
            event.charactersIgnoringModifiers == "d"
        {
            dialog = nil
            return true
        }
        let isCommand = event.modifierFlags.intersection([.command, .option, .control, .shift]) == .command
        if isCommand, dialog == nil, palette == nil {
            if event.charactersIgnoringModifiers == "s" { return saveTyped() }
            if [36, 76].contains(event.keyCode), isEndOfDayOpen, panels.isEmpty {
                isEndOfDayOpen = false
                return true
            }
        }
        guard isPlain else { return false }
        if palette != nil { return handleInPalette(event.keyCode, isComposing: (responder as? NSTextView)?.hasMarkedText() == true) }
        switch event.keyCode {
        case 53:
            if closeTopmost() { return true }
            // Out of the field first, so that zen mode does not end while you type.
            if isTyping { return window?.makeFirstResponder(nil) ?? false }
            guard isZen else { return false }
            isZen = false
            return true
        case 48 where !isInField:
            // The list has the keyboard still, but is under a menu. Tab starts in the menu.
            if isScreenCovered, responder is ListStop.KeyView { window?.makeFirstResponder(nil) }
            // Also from a text area, which would put a tab in the text. Option-Tab still does.
            if event.modifierFlags.contains(.shift) { window?.selectPreviousKeyView(nil) } else { window?.selectNextKeyView(nil) }
            return true
        case 125 where !isTyping && !isScreenCovered: return moveSelection(1, extending: event.modifierFlags.contains(.shift))
        case 126 where !isTyping && !isScreenCovered: return moveSelection(-1, extending: event.modifierFlags.contains(.shift))
        case 36, 76, 49, 51, 117:
            if isOnList, !isScreenCovered, selected?.isSeveral == true { return changeSelected(event.keyCode) }
            return changeOne(event.keyCode, isTyping: isTyping, isOnList: isOnList)
        default: return false
        }
    }

    /// The field has every other key. An input method has all of them while it composes, such as Return to take a word.
    private func handleInPalette(_ key: UInt16, isComposing: Bool) -> Bool {
        guard !isComposing else { return false }
        switch key {
        case 125: moveHighlight(1)
        case 126: moveHighlight(-1)
        case 36, 76: submitPalette()
        case 53: leavePalette()
        // The field is all there is to type in.
        case 48: break
        default: return false
        }
        return true
    }

    /// A click on a row. With ⌘ it adds the row, or takes it out, and with ⇧ it adds the rows up to it.
    func click(_ action: RecordID<Action>, _ keys: NSEvent.ModifierFlags) {
        if keys.contains(.command) {
            toggleSelection(of: action)
        } else if keys.contains(.shift) {
            extendSelection(to: action)
        } else {
            select(action)
        }
    }
    /// Return, Space, and Delete, for several selected Actions.
    private func changeSelected(_ key: UInt16) -> Bool {
        guard !isUnreachable, key == 49 || canPlanSelected else { return false }
        switch key {
        case 49: Task { await completeSelected() }
        case 36, 76: askToMoveSelected()
        default: Task { await dropSelected() }
        }
        return true
    }
    private func changeOne(_ key: UInt16, isTyping: Bool, isOnList: Bool) -> Bool {
        switch key {
        case 36, 76: return isOnList && !isScreenCovered && openMenuOfSelection()
        case 49 where !isTyping && !isScreenCovered && isOnList:
            guard let action = plan?.actions.first(where: { $0.id == selection }), !isUnreachable, !action.isExpected else { return false }
            Task { await toggleDone(action) }
            return true
        case 51 where isOnList && !isScreenCovered, 117 where isOnList && !isScreenCovered:
            guard let action = plan?.actions.first(where: { $0.id == selection }), hasMenu(action), action.isOpen else { return false }
            Task { await apply(.drop(on: today), to: action.id) }
            return true
        default: return false
        }
    }

    /// ⌘Z: takes back typing while there is some, then the last change to an Action.
    public func undo(in window: NSWindow) {
        if let typing = typing(in: window) { typing.undo() } else { Task { await undo() } }
    }
    public func canUndo(in window: NSWindow) -> Bool { typing(in: window) != nil || canUndo }
    private func typing(in window: NSWindow) -> UndoManager? {
        guard let typing = (window.firstResponder as? NSText)?.undoManager, typing.canUndo else { return nil }
        return typing
    }
    /// What was typed so far is being saved, or something else changes, so the next ⌘Z is about that.
    func forgetTyping() {
        for window in NSApp.windows {
            guard let text = window.firstResponder as? NSTextView else { continue }
            // Or the next letters join the ones that are forgotten.
            text.breakUndoCoalescing()
            text.undoManager?.removeAllActions()
        }
    }

    private func moveSelection(_ step: Int, extending: Bool) -> Bool {
        func next<T: Equatable>(_ items: [T], after current: T?) -> T? {
            guard let index = current.flatMap(items.firstIndex(of:)) else { return step > 0 ? items.first : items.last }
            return items[min(max(index + step, 0), items.count - 1)]
        }
        switch place {
        case .day:
            let action = next(plan?.actions.map(\.id) ?? [], after: selection)
            if extending, let action { extendSelection(to: action) } else { select(action) }
        case .aspiration(let id):
            guard let life, let aspiration = life.alignment.aspiration(id) else { return false }
            let nodes = AspirationPlan(life, aspiration).goals.flatMap { goal in
                [Node.goal(goal.goal.id)]
                    + goal.children.map {
                        switch $0 {
                        case .project(let project): Node.project(project.id)
                        case .routine(let routine): Node.routine(routine.id)
                        }
                    }
            }
            node = next(nodes, after: node ?? nodes.first)
        case .neuroBits:
            if let bit = next(knowledge?.neuroBits(in: bitFilter).map(\.id) ?? [], after: selectedBit) { choose(bit) }
        case .people: selectedPerson = next(knowledge?.quietestFirst.map(\.id) ?? [], after: selectedPerson)
        default: return false
        }
        return true
    }
}

/// Who had the keyboard when the palette opened, and what was selected there.
@MainActor struct KeyboardPlace {
    private(set) weak var window: ZoomWindow?
    private weak var view: NSView?
    private var selection: NSRange?

    /// Takes the keyboard away at once, so that no fast letter lands in the old field.
    /// `isGoing` when what has the keyboard closes with the palette's opening.
    init(in window: ZoomWindow, isGoing: Bool) {
        self.window = window
        if !isGoing {
            let text = window.firstResponder as? NSTextView
            // A text field types through an editor that every field of the window shares.
            view = text?.isFieldEditor == true ? text?.delegate as? NSView : window.firstResponder as? NSView
            selection = text?.selectedRange()
        }
        window.makeFirstResponder(nil)
    }

    /// Focusing a field selects all of its text, and the next key would erase it, so the selection comes back too.
    /// `false` when it has left the window.
    func giveBack() -> Bool {
        guard let window else { return false }
        // The palette leaves the window, and what it covered takes the keyboard again.
        window.contentView?.layoutSubtreeIfNeeded()
        guard let view, view.window === window, window.makeFirstResponder(view) else { return false }
        if let selection, let text = window.firstResponder as? NSTextView { text.setSelectedRange(selection) }
        return true
    }
}

/// Holds the keyboard for the list of Actions, so that Tab stops there between the header and the footer.
///
/// An AppKit view, because in a window that is not in front, SwiftUI does not take Tab from a `focusable` view.
/// Scenarios and simulated users work in such a window.
struct ListStop: View {
    let store: AppStore
    @StateObject private var holder = Holder()

    var body: some View {
        Representable(holder: holder, gotKeyboard: store.listGotKeyboard)
            .answers(.actionList, of: store) { holder.view.window?.makeFirstResponder(holder.view) }
    }

    final class KeyView: NSView {
        var gotKeyboard: () -> Void = {}
        override var acceptsFirstResponder: Bool { true }
        override func becomeFirstResponder() -> Bool {
            gotKeyboard()
            return true
        }
    }
    @MainActor private final class Holder: ObservableObject { let view = KeyView() }
    private struct Representable: NSViewRepresentable {
        let holder: Holder
        let gotKeyboard: () -> Void
        func makeNSView(context: Context) -> KeyView {
            holder.view.setAccessibilityElement(true)
            holder.view.setAccessibilityRole(.group)
            holder.view.setAccessibilityLabel("Actions")
            return holder.view
        }
        func updateNSView(_ view: KeyView, context: Context) { view.gotKeyboard = gotKeyboard }
    }
}
