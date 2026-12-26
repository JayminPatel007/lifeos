import AppKit
import ApplicationServices
import Foundation

package struct Failure: Error, CustomStringConvertible {
    package let description: String
    package init(_ description: String) { self.description = description }
}

/// The real app in its own process, driven through macOS Accessibility: the
/// same names and actions VoiceOver uses.
package final class AppDriver {
    private let pid: pid_t
    /// Nil for an app that something else started.
    private let process: Process?
    let element: AXUIElement
    private let snapshotFile: URL

    package convenience init(binary: String, arguments: [String]) throws {
        try Self.checkAccess()
        let file = FileManager.default.temporaryDirectory.appending(path: "lifeos-\(UUID().uuidString).png")
        let process = Process()
        process.executableURL = URL(fileURLWithPath: binary)
        process.arguments = arguments + ["--background", "--snapshot", file.path]
        try process.run()
        self.init(pid: process.processIdentifier, process: process, snapshotFile: file)
    }

    /// Joins an app that is already running, started with `--snapshot snapshotFile`.
    package convenience init(attachedTo pid: pid_t, snapshotFile: URL) throws {
        try Self.checkAccess()
        self.init(pid: pid, process: nil, snapshotFile: snapshotFile)
    }

    private init(pid: pid_t, process: Process?, snapshotFile: URL) {
        (self.pid, self.process, self.snapshotFile) = (pid, process, snapshotFile)
        element = AXUIElementCreateApplication(pid)
    }

    private var isRunning: Bool { process?.isRunning ?? (kill(pid, 0) == 0) }

    package static func checkAccess() throws {
        guard AXIsProcessTrusted() else {
            throw Failure(
                "This terminal may not control other apps. Allow it in System Settings > Privacy & Security > Accessibility.")
        }
        // macOS hides every window from other apps while the screen is locked.
        let session = CGSessionCopyCurrentDictionary() as? [String: Any]
        guard session?["CGSSessionScreenIsLocked"] as? Bool != true else {
            throw Failure("The screen is locked. Unlock it, then run this again.")
        }
    }

    /// Ends the app, also when it asks about text that is not saved.
    package func quit() {
        process?.terminate()
        try? waitUntilQuit(seconds: 5)
        if isRunning { kill(pid, SIGKILL) }
        process?.waitUntilExit()
        try? FileManager.default.removeItem(at: snapshotFile)
    }

    /// Asks it to quit from outside, as the menu bar program does before a restore.
    package func askToQuit() { NSRunningApplication(processIdentifier: pid)?.terminate() }

    package func waitUntilQuit(seconds: Double = 10) throws {
        let deadline = Date().addingTimeInterval(seconds)
        while isRunning {
            guard Date() < deadline else { throw Failure("the app did not quit. On screen: \(names().joined(separator: " | "))") }
            Thread.sleep(forTimeInterval: 0.05)
        }
    }

    // MARK: Finding

    func attribute(_ element: AXUIElement, _ name: String) -> Any? {
        var value: CFTypeRef?
        return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
    }

    private func texts(_ element: AXUIElement) -> [String] {
        [kAXDescriptionAttribute, kAXTitleAttribute, kAXValueAttribute].compactMap { attribute(element, $0) as? String }
    }

    /// macOS lists only the windows of the current Space. The main window is still
    /// there when the person at this Mac has gone to another, such as a full-screen app.
    func openWindows() -> [AXUIElement] {
        // Behind a locked screen macOS gives the app itself for a window, and looking through it never ends.
        func isWindow(_ element: AXUIElement) -> Bool { attribute(element, kAXRoleAttribute) as? String == kAXWindowRole }
        let listed = (attribute(element, kAXWindowsAttribute) as? [AXUIElement] ?? []).filter(isWindow)
        return listed.isEmpty
            ? attribute(element, kAXMainWindowAttribute).map { [$0 as! AXUIElement] }?.filter(isWindow) ?? [] : listed
    }

    private func search(_ matches: (AXUIElement) -> Bool) -> AXUIElement? {
        var queue = openWindows()
        while !queue.isEmpty {
            let next = queue.removeFirst()
            if matches(next) { return next }
            queue += (attribute(next, kAXChildrenAttribute) as? [AXUIElement]) ?? []
        }
        return nil
    }

    /// Every name on screen, to explain a failure.
    package func names() -> [String] {
        var found: [String] = []
        _ = search { found += texts($0).filter { !$0.isEmpty }; return false }
        return found
    }

    private func find(_ name: String, role: String? = nil) throws -> AXUIElement {
        var match: AXUIElement?
        try wait("“\(name)” to appear") {
            match = search {
                texts($0).contains(name) && (role == nil || attribute($0, kAXRoleAttribute) as? String == role)
            }
            return match != nil
        }
        return match!
    }

    package func wait(_ what: String, seconds: Double = 10, until condition: () throws -> Bool) throws {
        let deadline = Date().addingTimeInterval(seconds)
        while try !condition() {
            guard isRunning else { throw Failure("the app quit while waiting for \(what)") }
            guard Date() < deadline else {
                throw Failure("timed out waiting for \(what). On screen: \(names().filter { !$0.hasPrefix("Open ") || !$0.contains("day, ") }.joined(separator: " | "))")
            }
            Thread.sleep(forTimeInterval: 0.05)
        }
    }

    /// How long it takes after `act` until the button `name` is at `point` on the display. It looks only there, which
    /// is much faster than looking for the name.
    package func time(until name: String, isAt point: CGPoint, after act: () -> Void) throws -> Duration {
        let start = ContinuousClock.now
        act()
        while true {
            var found: AXUIElement?
            AXUIElementCopyElementAtPosition(element, Float(point.x), Float(point.y), &found)
            if let found, texts(found).contains(name) { return ContinuousClock.now - start }
            guard ContinuousClock.now - start < .seconds(5) else { throw Failure("“\(name)” did not come to \(point)") }
        }
    }

    package func see(_ text: String) throws { _ = try find(text) }
    package func isShowing(_ text: String) -> Bool { search { texts($0).contains(text) } != nil }
    package func value(of name: String) throws -> String? {
        attribute(try find(name), kAXValueAttribute) as? String
    }

    /// What a field holds. A label beside it can have the same name.
    package func text(in name: String, role: String = kAXTextFieldRole) throws -> String {
        attribute(try find(name, role: role), kAXValueAttribute) as? String ?? ""
    }

    package func height(of name: String) throws -> CGFloat { frame(try find(name))?.height ?? 0 }

    /// Where a control or a text is on the display, in points.
    package func area(of name: String, role: String = kAXButtonRole) throws -> CGRect {
        frame(try find(name, role: role)) ?? .null
    }

    /// The room for text in a field, in points.
    package func width(of name: String) throws -> CGFloat {
        frame(try find(name, role: kAXTextFieldRole))?.width ?? 0
    }

    // MARK: Acting

    package func press(_ name: String) throws {
        // A button is disabled while its last change saves.
        try wait("“\(name)” to be enabled") { try isEnabled(name) }
        let result = AXUIElementPerformAction(try find(name, role: kAXButtonRole), kAXPressAction as CFString)
        // A press that shows a text editor reports a failure, although it worked.
        // The step after it checks what it did.
        guard result == .success || result == .failure else { throw Failure("could not press “\(name)”: error \(result.rawValue)") }
    }

    /// Does one of the actions that VoiceOver offers for a button.
    package func perform(_ action: String, on name: String) throws {
        let button = try find(name, role: kAXButtonRole)
        var names: CFArray?
        AXUIElementCopyActionNames(button, &names)
        guard let full = (names as? [String])?.first(where: { $0.hasPrefix("Name:\(action)\n") }) else {
            throw Failure("“\(name)” has no action “\(action)”")
        }
        AXUIElementPerformAction(button, full as CFString)
    }

    /// Types into a field and presses Return.
    package func enter(_ text: String, into name: String) throws {
        try type(text, into: name)
        key(36)
    }

    /// Sends one key to the app, and never to another.
    package func key(_ code: CGKeyCode, _ flags: CGEventFlags = []) {
        for isDown in [true, false] {
            let event = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: isDown)
            event?.flags = flags
            send(event)
        }
    }

    func send(_ event: CGEvent?) { event?.postToPid(pid) }

    package func isEnabled(_ name: String) throws -> Bool {
        attribute(try find(name, role: kAXButtonRole), kAXEnabledAttribute) as? Bool ?? false
    }
    /// Waits until `text` is on screen with no button over or under it.
    package func seeUncovered(_ text: String) throws {
        let place = try find(text)
        guard let area = frame(place)?.insetBy(dx: 2, dy: 2) else { throw Failure("“\(text)” has no place") }
        var covered: String?
        _ = search {
            guard attribute($0, kAXRoleAttribute) as? String == kAXButtonRole, frame($0)?.intersects(area) == true
            else { return false }
            covered = texts($0).first { !$0.isEmpty }
            return true
        }
        if let covered { throw Failure("“\(text)” and “\(covered)” overlap") }
    }
    package func gone(_ text: String) throws { try wait("“\(text)” to go") { !isShowing(text) } }

    package func focus(_ name: String, role: String = kAXTextFieldRole) throws {
        AXUIElementSetAttributeValue(try find(name, role: role), kAXFocusedAttribute as CFString, kCFBooleanTrue)
    }
    package func isFocused(_ name: String, role: String = kAXTextFieldRole) throws -> Bool {
        attribute(try find(name, role: role), kAXFocusedAttribute) as? Bool ?? false
    }
    package func isSelected(_ name: String) throws -> Bool {
        attribute(try find(name, role: kAXButtonRole), kAXSelectedAttribute) as? Bool ?? false
    }

    /// Brings the app to the front, as a click on its window does, and then gives the front back.
    package func activate() throws {
        // An app that is in front already is not told that it became active, so the Finder goes first.
        if isInFront {
            guard let finder = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.finder").first else {
                throw Failure("the Finder is not running")
            }
            // Through Accessibility, as below, macOS at times says yes and leaves the app in front.
            finder.activate()
            try wait("the app to be in the background") { !isInFront }
        }
        let previous = NSWorkspace.shared.frontmostApplication
        defer { previous?.activate() }
        Self.bringToFront(element)
        try wait("the app to be active") { isInFront }
    }
    private var isInFront: Bool { attribute(element, kAXFrontmostAttribute) as? Bool == true }
    private static func bringToFront(_ app: AXUIElement) {
        AXUIElementSetAttributeValue(app, kAXFrontmostAttribute as CFString, kCFBooleanTrue)
    }

    /// Presses the red button of the window.
    package func closeWindow() throws {
        guard let window = openWindows().first, let button = attribute(window, kAXCloseButtonAttribute) else {
            throw Failure("the window has no close button")
        }
        AXUIElementPerformAction(button as! AXUIElement, kAXPressAction as CFString)
    }

    package func windowSize() throws -> CGSize {
        guard let size = openWindows().first.flatMap(frame)?.size else { throw Failure("there is no window") }
        return size
    }

    /// Makes the window this large, or as near to it as it goes.
    package func resize(to size: CGSize) throws {
        guard let window = openWindows().first else { throw Failure("there is no window") }
        var size = size
        AXUIElementSetAttributeValue(window, kAXSizeAttribute as CFString, AXValueCreate(.cgSize, &size)!)
    }

    /// Types into a field or a text area.
    package func type(_ text: String, into name: String, role: String = kAXTextFieldRole) throws {
        let field = try find(name, role: role)
        AXUIElementSetAttributeValue(field, kAXFocusedAttribute as CFString, kCFBooleanTrue)
        let result = AXUIElementSetAttributeValue(field, kAXValueAttribute as CFString, text as CFString)
        guard result == .success else { throw Failure("could not type into “\(name)”: error \(result.rawValue)") }
    }

    /// Clicks with the mouse, through the app's own hook. `press` goes through Accessibility, as VoiceOver does.
    package func click(_ name: String, role: String = kAXButtonRole) throws {
        guard let window = openWindows().first.flatMap(frame), let area = frame(try find(name, role: role)) else {
            throw Failure("“\(name)” has no place")
        }
        try "\(area.midX - window.minX) \(window.maxY - area.midY)"
            .write(to: snapshotFile.appendingPathExtension("scroll"), atomically: true, encoding: .utf8)
        kill(pid, SIGUSR2)
    }

    /// Scrolls what is at a point, through the app's own hook.
    func scrollContent(atX x: Double, fromBottom y: Double, dx: Double, dy: Double) throws {
        try "\(x) \(y) \(dx) \(dy)".write(to: snapshotFile.appendingPathExtension("scroll"), atomically: true, encoding: .utf8)
        kill(pid, SIGUSR2)
    }

    /// Saves what the window shows, at twice the point size on a Retina display.
    package func snapshot(to file: URL) throws {
        // Lets hover and focus changes settle.
        Thread.sleep(forTimeInterval: 0.3)
        try? FileManager.default.removeItem(at: snapshotFile)
        kill(pid, SIGUSR1)
        try wait("the snapshot") { FileManager.default.fileExists(atPath: snapshotFile.path) }
        try? FileManager.default.removeItem(at: file)
        try FileManager.default.copyItem(at: snapshotFile, to: file)
    }
}
