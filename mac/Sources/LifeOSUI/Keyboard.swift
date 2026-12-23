import AppKit
import LifeOSDomain

extension AppStore {
    /// The keys that no focused control has taken. `true` when it was used.
    public func handle(_ event: NSEvent) -> Bool {
        let window = event.window ?? NSApp.windows.first
        let responder = window?.firstResponder
        let isTyping = responder is NSText
        let isPlain = event.modifierFlags.intersection([.command, .option, .control]).isEmpty
        if isAskingToDiscard, event.modifierFlags.intersection([.command, .option, .control]) == .command,
            event.charactersIgnoringModifiers == "d"
        {
            dialog = nil
            return true
        }
        guard isPlain else { return false }
        switch event.keyCode {
        case 53:
            if closeTopmost() { return true }
            if isTyping { return window?.makeFirstResponder(nil) ?? false }
            return false
        case 125 where !isTyping && dialog == nil: return moveSelection(1)
        case 126 where !isTyping && dialog == nil: return moveSelection(-1)
        case 49 where !isTyping && dialog == nil && (responder === window || responder === window?.contentView):
            guard let action = plan?.actions.first(where: { $0.id == selection }), !isUnreachable, !action.isExpected else { return false }
            Task { await toggleDone(action) }
            return true
        default: return false
        }
    }

    public enum Command: Int { case focus, alignment, cycles, knowledge, newAction, theme }
    public func perform(_ command: Command) {
        guard command == .theme || mayLeaveForm() else { return }
        switch command {
        case .focus: open(.focus)
        case .alignment: open(.alignment)
        case .cycles: open(.cycles)
        case .knowledge: open(.knowledge)
        case .newAction: planAction()
        case .theme: switchTheme()
        }
    }

    private func moveSelection(_ step: Int) -> Bool {
        func next<T: Equatable>(_ items: [T], after current: T?) -> T? {
            guard let index = current.flatMap(items.firstIndex(of:)) else { return step > 0 ? items.first : items.last }
            return items[min(max(index + step, 0), items.count - 1)]
        }
        switch place {
        case .day: selection = next(plan?.actions.map(\.id) ?? [], after: selection)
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
        case .neuroBits: selectedBit = next(knowledge?.neuroBits.map(\.id) ?? [], after: selectedBit)
        case .people: selectedPerson = next(knowledge?.quietestFirst.map(\.id) ?? [], after: selectedPerson)
        default: return false
        }
        return true
    }
}
