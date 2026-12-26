import ApplicationServices
import Foundation

/// What a person can find on the window, and use by the name they read.
extension AppDriver {
    package struct Item {
        let element: AXUIElement
        let role: String
        package let name: String
        let value: String?
        let isEnabled: Bool, isSelected: Bool, isFocused: Bool
        /// False for what is scrolled out of sight.
        package let isVisible: Bool
        /// False also for what is partly scrolled out of sight.
        let isWhole: Bool

        package var isControl: Bool { role != "text" }
        var isPressable: Bool { ["button", "link", "checkbox", "menu button", "pop up button"].contains(role) }
        var isField: Bool { ["field", "text area"].contains(role) }

        package var line: String {
            var line = role == "text" ? "text \"\(name)\"" : "\(role) \"\(name)\""
            if let value, value != name { line += " = \"\(value)\"" }
            for (isOn, word) in [(isSelected, "selected"), (isFocused, "focused"), (!isEnabled, "disabled")] where isOn {
                line += " (\(word))"
            }
            return line
        }
    }

    func frame(_ element: AXUIElement) -> CGRect? {
        guard let position = attribute(element, kAXPositionAttribute), let size = attribute(element, kAXSizeAttribute)
        else { return nil }
        var rect = CGRect.zero
        AXValueGetValue(position as! AXValue, .cgPoint, &rect.origin)
        AXValueGetValue(size as! AXValue, .cgSize, &rect.size)
        return rect
    }

    private func children(_ element: AXUIElement) -> [AXUIElement] {
        (attribute(element, kAXChildrenAttribute) as? [AXUIElement]) ?? []
    }

    private func windows() throws -> [AXUIElement] {
        var windows: [AXUIElement] = []
        try wait("the window") {
            windows = openWindows()
            return !windows.isEmpty
        }
        return windows
    }

    /// Everything named in the window, in reading order of its structure.
    package func items() throws -> [Item] {
        let focused = attribute(element, kAXFocusedUIElementAttribute).map { $0 as! AXUIElement }
        var items: [Item] = []
        func visit(_ next: AXUIElement, _ clip: CGRect) {
            let kind = attribute(next, kAXRoleAttribute) as? String ?? ""
            let area = frame(next) ?? clip
            func text(_ name: String) -> String? { (attribute(next, name) as? String).flatMap { $0.isEmpty ? nil : $0 } }
            let role: String? =
                switch kind {
                case kAXButtonRole: "button"
                case "AXLink": "link"
                case kAXCheckBoxRole: "checkbox"
                case kAXMenuButtonRole: "menu button"
                case kAXPopUpButtonRole: "pop up button"
                case kAXTextFieldRole: "field"
                case kAXTextAreaRole: "text area"
                case kAXScrollAreaRole, kAXScrollBarRole, kAXWindowRole: nil
                default: "text"
                }
            let label = text(kAXDescriptionAttribute) ?? text(kAXTitleAttribute), value = text(kAXValueAttribute)
            let isControl = role != nil && role != "text"
            // The three window buttons have a role description and no name of ours.
            let isWindowButton = attribute(next, kAXSubroleAttribute).flatMap { $0 as? String }
                .map { ["AXCloseButton", "AXMinimizeButton", "AXFullScreenButton", "AXZoomButton"].contains($0) } ?? false
            if let role, !isWindowButton, label != nil || value != nil || isControl {
                items.append(
                    Item(
                        element: next, role: role, name: label ?? (isControl ? "" : value ?? ""), value: value,
                        isEnabled: attribute(next, kAXEnabledAttribute) as? Bool ?? true,
                        isSelected: attribute(next, kAXSelectedAttribute) as? Bool ?? false,
                        isFocused: focused.map { CFEqual($0, next) } ?? false,
                        isVisible: clip.contains(CGPoint(x: area.midX, y: area.midY)),
                        isWhole: clip.insetBy(dx: -1, dy: -1).contains(area)))
            }
            // A field's text is its value already.
            guard role != "field", role != "text area" else { return }
            let inner = kind == kAXScrollAreaRole || kind == kAXWindowRole ? clip.intersection(area) : clip
            children(next).forEach { visit($0, inner) }
        }
        try windows().forEach { visit($0, .infinite) }
        return items
    }

    /// Whether something named `name` is there and not scrolled away.
    package func isInSight(_ name: String) throws -> Bool { try items().contains { $0.name == name && $0.isVisible } }

    /// Whether something named `name` is there with no part of it scrolled away.
    package func isWhollyInSight(_ name: String) throws -> Bool { try items().contains { $0.name == name && $0.isWhole } }

    private func pick(_ name: String, _ number: Int?, from all: [Item], _ kind: String) throws -> Item {
        let named = all.filter { $0.name == name }
        let seen = named.filter(\.isVisible)
        guard !seen.isEmpty else {
            if !named.isEmpty { throw Failure("“\(name)” is scrolled out of sight. Scroll to it first.") }
            let near = all.filter { $0.isVisible && $0.name.localizedCaseInsensitiveContains(name) }.map { "“\($0.name)”" }
            throw Failure("there is no \(kind) “\(name)”." + (near.isEmpty ? "" : " Close: \(near.prefix(5).joined(separator: ", "))"))
        }
        guard let number else {
            guard seen.count == 1 else {
                throw Failure("\(seen.count) are named “\(name)”. Add a number, 1 to \(seen.count), counting down the list.")
            }
            return seen[0]
        }
        guard seen.indices.contains(number - 1) else { throw Failure("only \(seen.count) are named “\(name)”.") }
        return seen[number - 1]
    }

    /// Presses what is in sight. Returns what to tell the person, if anything.
    package func pressVisible(_ name: String, _ number: Int?) throws -> String? {
        let item = try pick(name, number, from: items().filter(\.isPressable), "button")
        guard item.isEnabled else { throw Failure("“\(name)” is disabled.") }
        // The browser belongs to whoever owns this Mac.
        if item.role == "link" {
            let url = (attribute(item.element, kAXURLAttribute) as? URL)?.absoluteString ?? "its address"
            return "This would open \(url) in the browser. The driver does not."
        }
        let result = AXUIElementPerformAction(item.element, kAXPressAction as CFString)
        // As in `press`: showing a text editor reports a failure, although it worked.
        guard result == .success || result == .failure else { throw Failure("could not press “\(name)”: error \(result.rawValue)") }
        return nil
    }

    /// Replaces what a field in sight holds.
    package func fillVisible(_ name: String, _ number: Int?, with text: String) throws {
        let item = try pick(name, number, from: items().filter(\.isField), "field")
        guard item.isEnabled else { throw Failure("“\(name)” is disabled.") }
        AXUIElementSetAttributeValue(item.element, kAXFocusedAttribute as CFString, kCFBooleanTrue)
        let result = AXUIElementSetAttributeValue(item.element, kAXValueAttribute as CFString, text as CFString)
        guard result == .success else { throw Failure("could not type into “\(name)”: error \(result.rawValue)") }
    }

    /// Types on the keyboard, into whatever has the focus.
    package func typeKeys(_ text: String) {
        for character in text {
            let units = Array(String(character).utf16)
            for isDown in [true, false] {
                let event = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: isDown)
                event?.flags = []
                event?.keyboardSetUnicodeString(stringLength: units.count, unicodeString: units)
                send(event)
            }
            Thread.sleep(forTimeInterval: 0.01)
        }
    }

    /// The named controls and texts that are cut off by the edge of the window, or by the
    /// side of a part that scrolls the other way. What is only scrolled away is not among them.
    package func cutOff() throws -> [String] {
        var found: [String] = []
        func visit(_ next: AXUIElement, _ within: CGRect) {
            let kind = attribute(next, kAXRoleAttribute) as? String ?? ""
            guard var area = frame(next) else { return children(next).forEach { visit($0, within) } }
            if kind == kAXScrollAreaRole {
                let inside = children(next).filter { attribute($0, kAXRoleAttribute) as? String != kAXScrollBarRole }
                    .compactMap(frame).reduce(CGRect.null) { $0.union($1) }
                if !within.insetBy(dx: -1, dy: -1).contains(area) { found.append("a part that scrolls") }
                // It can show all of its content in the directions that it scrolls.
                area = inside.isNull ? area : inside
                return children(next).forEach { visit($0, area) }
            }
            let name = [kAXDescriptionAttribute, kAXTitleAttribute, kAXValueAttribute].lazy
                .compactMap { self.attribute(next, $0) as? String }.first { !$0.isEmpty }
            if let name, kind != kAXWindowRole, area.width > 0, !within.insetBy(dx: -1, dy: -1).contains(area) { found.append(name) }
            children(next).forEach { visit($0, within) }
        }
        for window in try windows() { if let area = frame(window) { children(window).forEach { visit($0, area) } } }
        return found
    }

    /// The names of the controls that are there more than once.
    package func controlsThereTwice() throws -> [String] {
        let names = try items().filter { $0.isControl && !$0.name.isEmpty }.map(\.name)
        return Dictionary(grouping: names) { $0 }.filter { $1.count > 1 }.keys.sorted()
    }

    // MARK: Scrolling

    package enum Direction: String, CaseIterable {
        case up, down, left, right
    }

    /// Each part that scrolls, with the ways it has more to show.
    private func scrollAreas() throws -> [(element: AXUIElement, ways: [Direction])] {
        var found: [(AXUIElement, [Direction])] = []
        func visit(_ next: AXUIElement) {
            if attribute(next, kAXRoleAttribute) as? String == kAXScrollAreaRole, let area = frame(next) {
                let inside = children(next).filter { attribute($0, kAXRoleAttribute) as? String != kAXScrollBarRole }
                    .compactMap(frame).reduce(CGRect.null) { $0.union($1) }
                let ways = Direction.allCases.filter { way in
                    guard !inside.isNull else { return false }
                    return switch way {
                    case .up: inside.minY < area.minY - 1
                    case .down: inside.maxY > area.maxY + 1
                    case .left: inside.minX < area.minX - 1
                    case .right: inside.maxX > area.maxX + 1
                    }
                }
                if !ways.isEmpty { found.append((next, ways)) }
            }
            children(next).forEach(visit)
        }
        try windows().forEach(visit)
        return found
    }

    package func scrollLines() throws -> [String] {
        try scrollAreas().enumerated().map { index, area in
            "scroll area \(index + 1): more \(area.ways.map(\.rawValue).joined(separator: " and "))"
        }
    }

    package func scroll(_ way: Direction, area number: Int?) throws {
        let all = try scrollAreas()
        if let number, !all.indices.contains(number - 1) { throw Failure("there is no scroll area \(number).") }
        guard let area = number.map({ all[$0 - 1] }) ?? all.first(where: { $0.ways.contains(way) }), area.ways.contains(way)
        else { throw Failure("there is nothing more \(way.rawValue).") }
        guard let content = try windows().first.flatMap(frame), let place = frame(area.element) else {
            throw Failure("the scroll area is gone.")
        }
        // Most of a page, so that a line or two stays in sight.
        let (dx, dy): (Double, Double) =
            switch way {
            case .up: (0, -0.8 * place.height)
            case .down: (0, 0.8 * place.height)
            case .left: (-0.8 * place.width, 0)
            case .right: (0.8 * place.width, 0)
            }
        try scrollContent(atX: place.midX - content.minX, fromBottom: content.maxY - place.midY, dx: dx, dy: dy)
    }
}
