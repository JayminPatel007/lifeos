import ApplicationServices
import Foundation

/// The menu of an app's menu bar icon, read and pressed through macOS Accessibility.
/// The menu does not open on screen, but the app fills it in as if it did.
package struct MenuBarIcon {
    package struct Item {
        package let title: String, isEnabled: Bool, level: Int
        fileprivate let element: AXUIElement
    }

    private let app: AXUIElement

    package init(pid: pid_t) throws {
        try AppDriver.checkAccess()
        app = AXUIElementCreateApplication(pid)
    }

    /// Every item, each before those of its own menu, at one level more. Lines between items are left out.
    package func items() throws -> [Item] {
        guard let bar = attribute(app, kAXExtrasMenuBarAttribute) else { throw Failure("the app has no menu bar icon") }
        var found: [Item] = []
        func walk(_ element: AXUIElement, _ level: Int) {
            let isItem = attribute(element, kAXRoleAttribute) as? String == kAXMenuItemRole
            if isItem, let title = attribute(element, kAXTitleAttribute) as? String, !title.isEmpty {
                let isEnabled = attribute(element, kAXEnabledAttribute) as? Bool ?? false
                found.append(Item(title: title, isEnabled: isEnabled, level: level, element: element))
            }
            for child in attribute(element, kAXChildrenAttribute) as? [AXUIElement] ?? [] {
                walk(child, isItem ? level + 1 : level)
            }
        }
        walk(bar as! AXUIElement, 0)
        return found
    }

    package func press(_ title: String) throws {
        guard let item = try items().first(where: { $0.title == title }) else { throw Failure("the menu has no “\(title)”") }
        // macOS reports success for an item that is off, and does nothing.
        guard item.isEnabled else { throw Failure("“\(title)” is off") }
        let result = AXUIElementPerformAction(item.element, kAXPressAction as CFString)
        guard result == .success else { throw Failure("could not press “\(title)”: error \(result.rawValue)") }
    }

    private func attribute(_ element: AXUIElement, _ name: String) -> Any? {
        var value: CFTypeRef?
        return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
    }
}
