import ApplicationServices
import Foundation

struct Failure: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}

/// The real app in its own process, driven through macOS Accessibility: the
/// same names and actions VoiceOver uses.
final class AppDriver {
    private let process = Process()
    private let element: AXUIElement
    private let snapshotFile: URL

    init(binary: String, arguments: [String]) throws {
        guard AXIsProcessTrusted() else {
            throw Failure(
                "This terminal may not control other apps. Allow it in System Settings > Privacy & Security > Accessibility.")
        }
        snapshotFile = FileManager.default.temporaryDirectory.appending(path: "lifeos-\(UUID().uuidString).png")
        process.executableURL = URL(fileURLWithPath: binary)
        process.arguments = arguments + ["--background", "--snapshot", snapshotFile.path]
        try process.run()
        element = AXUIElementCreateApplication(process.processIdentifier)
    }

    func quit() {
        process.terminate()
        process.waitUntilExit()
        try? FileManager.default.removeItem(at: snapshotFile)
    }

    // MARK: Finding

    private func attribute(_ element: AXUIElement, _ name: String) -> Any? {
        var value: CFTypeRef?
        return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
    }

    private func texts(_ element: AXUIElement) -> [String] {
        [kAXDescriptionAttribute, kAXTitleAttribute, kAXValueAttribute].compactMap { attribute(element, $0) as? String }
    }

    private func search(_ matches: (AXUIElement) -> Bool) -> AXUIElement? {
        var queue = (attribute(element, kAXWindowsAttribute) as? [AXUIElement]) ?? []
        while !queue.isEmpty {
            let next = queue.removeFirst()
            if matches(next) { return next }
            queue += (attribute(next, kAXChildrenAttribute) as? [AXUIElement]) ?? []
        }
        return nil
    }

    /// Every name on screen, to explain a failure.
    func names() -> [String] {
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

    func wait(_ what: String, seconds: Double = 10, until condition: () throws -> Bool) throws {
        let deadline = Date().addingTimeInterval(seconds)
        while try !condition() {
            guard process.isRunning else { throw Failure("the app quit while waiting for \(what)") }
            guard Date() < deadline else {
                throw Failure("timed out waiting for \(what). On screen: \(names().joined(separator: " | "))")
            }
            Thread.sleep(forTimeInterval: 0.05)
        }
    }

    func see(_ text: String) throws { _ = try find(text) }
    func isShowing(_ text: String) -> Bool { search { texts($0).contains(text) } != nil }
    func value(of name: String) throws -> String? {
        attribute(try find(name), kAXValueAttribute) as? String
    }

    // MARK: Acting

    func press(_ name: String) throws {
        let result = AXUIElementPerformAction(try find(name, role: kAXButtonRole), kAXPressAction as CFString)
        guard result == .success else { throw Failure("could not press “\(name)”: error \(result.rawValue)") }
    }

    /// Types into a field and presses Return.
    func enter(_ text: String, into name: String) throws {
        let field = try find(name, role: kAXTextFieldRole)
        AXUIElementSetAttributeValue(field, kAXFocusedAttribute as CFString, kCFBooleanTrue)
        let result = AXUIElementSetAttributeValue(field, kAXValueAttribute as CFString, text as CFString)
        guard result == .success else { throw Failure("could not type into “\(name)”: error \(result.rawValue)") }
        for isDown in [true, false] {
            CGEvent(keyboardEventSource: nil, virtualKey: 36, keyDown: isDown)?.postToPid(process.processIdentifier)
        }
    }

    /// Saves what the window shows, at twice the point size on a Retina display.
    func snapshot(to file: URL) throws {
        // Lets hover and focus changes settle.
        Thread.sleep(forTimeInterval: 0.3)
        try? FileManager.default.removeItem(at: snapshotFile)
        kill(process.processIdentifier, SIGUSR1)
        try wait("the snapshot") { FileManager.default.fileExists(atPath: snapshotFile.path) }
        try? FileManager.default.removeItem(at: file)
        try FileManager.default.copyItem(at: snapshotFile, to: file)
        print("  saved \(file.lastPathComponent)")
    }
}
