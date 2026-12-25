import AppKit
import LifeOSDomain
import LifeOSServer
import LifeOSUI
import SwiftUI

/// What `scripts/bundle.sh` wrote into the app. Without a bundle, this is the
/// development app, so a build from source never opens the installed data.
enum Installed {
    static let name = Bundle.main.object(forInfoDictionaryKey: "LifeOSName") as? String ?? "LifeOS Dev"
    static let serverPort = Bundle.main.object(forInfoDictionaryKey: "LifeOSServerPort") as? Int ?? 50051
    /// Only prod reminds, so that a Mac with a rehearsal or a build from source is not told twice, or of test data.
    static let reminds = Bundle.main.object(forInfoDictionaryKey: "LifeOSReminds") as? Bool ?? false
}

/// LifeOS [--server ip:port] [--today YYYY-MM-DD] [--theme dark|light] [--zoom percent] [--background] [--snapshot file.png] [--reminders file.txt] [--time-screens file]
///
/// `--today` fixes the date, `--background` never takes focus, and
/// `--snapshot` writes the window's content on SIGUSR1, and scrolls on SIGUSR2.
/// `--reminders` writes the reminders to a file in place of giving them.
/// `--time-screens` opens every screen a few times, adds how long each took to a file, and quits.
/// Scenarios, scripts/perf.sh, and the user-test skill use these.
struct Options {
    var host = "127.0.0.1", port = Installed.serverPort
    var today: Day?
    var theme: Theme?
    var zoom: Zoom?
    var background = false
    var snapshot: URL?, reminders: URL?, screenTimes: URL?
    /// Another server, or another date, has other Actions than the ones to be reminded of.
    var isOrdinary = true

    init?(_ arguments: [String]) {
        var rest = arguments[...]
        while let flag = rest.popFirst() {
            if flag == "--background" { background = true; continue }
            guard let value = rest.popFirst() else { return nil }
            switch flag {
            case "--server":
                let parts = value.split(separator: ":")
                guard parts.count == 2, let port = Int(parts[1]) else { return nil }
                (host, self.port, isOrdinary) = (String(parts[0]), port, false)
            case "--today":
                guard let day = Day(iso: value) else { return nil }
                (today, isOrdinary) = (day, false)
            case "--theme":
                guard ["dark", "light"].contains(value) else { return nil }
                theme = value == "light" ? .light : .dark
            case "--zoom":
                guard let percent = Int(value) else { return nil }
                zoom = Zoom(percent: percent)
            case "--snapshot": snapshot = URL(fileURLWithPath: value)
            case "--time-screens": screenTimes = URL(fileURLWithPath: value)
            case "--reminders": reminders = URL(fileURLWithPath: value)
            default: return nil
            }
        }
    }
}

func localToday() -> Day {
    let parts = Calendar(identifier: .gregorian).dateComponents([.year, .month, .day], from: Date())
    guard let year = parts.year, let month = parts.month, let day = parts.day,
        let today = Day(year: year, month: month, day: day)
    else { fatalError("the system clock has no date") }
    return today
}

func localTime() -> TimeOfDay {
    let parts = Calendar(identifier: .gregorian).dateComponents([.hour, .minute], from: Date())
    return TimeOfDay(hour: parts.hour ?? 0, minute: parts.minute ?? 0)!
}

guard let options = Options(Array(CommandLine.arguments.dropFirst())) else {
    FileHandle.standardError.write(
        Data("usage: LifeOS [--server ip:port] [--today YYYY-MM-DD] [--theme dark|light] [--zoom percent] [--time-screens file]\n".utf8))
    exit(1)
}

@MainActor final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationShouldTerminateAfterLastWindowClosed(_ app: NSApplication) -> Bool { true }
    func applicationDidBecomeActive(_ notification: Notification) { Task { await store.becameActive() } }

    /// Saves what is typed, and asks about what only a person can finish.
    func applicationShouldTerminate(_ app: NSApplication) -> NSApplication.TerminateReply {
        guard store.hasUnsavedText else { return .terminateNow }
        Task {
            let unsaved = await store.saveAllText()
            app.reply(toApplicationShouldTerminate: unsaved.isEmpty || mayLose(unsaved))
        }
        return .terminateLater
    }
    private func mayLose(_ unsaved: [String]) -> Bool {
        let alert = NSAlert()
        alert.messageText = "Some text is not saved"
        alert.informativeText = unsaved.joined(separator: "\n")
        alert.addButton(withTitle: "Go back")
        alert.addButton(withTitle: "Quit without saving")
        return alert.runModal() == .alertSecondButtonReturn
    }
}

extension AppDelegate: NSWindowDelegate {
    /// Closing the window quits, so it waits for the same answer.
    func windowShouldClose(_ window: NSWindow) -> Bool {
        NSApplication.shared.terminate(nil)
        return false
    }
}

let app = NSApplication.shared
let delegate = AppDelegate()
app.delegate = delegate
app.setActivationPolicy(options.background ? .accessory : .regular)

// Without an Edit menu, copy, paste and undo do nothing in a text field.
let menu = NSMenu()
let appMenu = NSMenu(), editMenu = NSMenu(title: "Edit")
appMenu.addItem(withTitle: "Quit \(Installed.name)", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
for (title, action, key) in [
    ("Redo", Selector(("redo:")), "Z"), ("Cut", #selector(NSText.cut(_:)), "x"),
    ("Copy", #selector(NSText.copy(_:)), "c"), ("Paste", #selector(NSText.paste(_:)), "v"),
    ("Select All", #selector(NSText.selectAll(_:)), "a"),
] { editMenu.addItem(withTitle: title, action: action, keyEquivalent: key) }
let undoItem = NSMenuItem(title: "Undo", action: #selector(CommandTarget.undo(_:)), keyEquivalent: "z")
editMenu.insertItem(undoItem, at: 0)
for submenu in [appMenu, editMenu] {
    let item = NSMenuItem()
    item.submenu = submenu
    menu.addItem(item)
}
app.mainMenu = menu

let repository: GRPCRepository
do { repository = try GRPCRepository(host: options.host, port: options.port) } catch {
    FileHandle.standardError.write(Data("error: \(error)\n".utf8))
    exit(1)
}
let fixedToday = options.today
/// The theme that was chosen last. Scenarios name theirs, and it is not kept.
let savedTheme: Theme = UserDefaults.standard.string(forKey: "theme") == "light" ? .light : .dark
weak var themedWindow: NSWindow?
@MainActor func reminding() -> Reminding? {
    // A scenario starts without them, at midnight, and its choice is not kept.
    if let file = options.reminders {
        return Reminding(center: ReminderFile(file: file), isOn: false, save: { _ in }) { TimeOfDay(hour: 0, minute: 0)! }
    }
    guard Installed.reminds, options.isOrdinary else { return nil }
    return Reminding(
        center: NotificationReminders(), isOn: UserDefaults.standard.bool(forKey: "reminders"),
        save: { UserDefaults.standard.set($0, forKey: "reminders") }, now: localTime)
}
let store = AppStore(
    repository: repository, theme: options.theme ?? savedTheme,
    saveTheme: { theme in
        themedWindow?.appearance = NSAppearance(named: theme == .light ? .aqua : .darkAqua)
        if options.theme == nil { UserDefaults.standard.set(theme == .light ? "light" : "dark", forKey: "theme") }
    },
    reminding: reminding()
) { fixedToday ?? localToday() }

@MainActor final class CommandTarget: NSObject, NSMenuItemValidation {
    @objc func undo(_ item: NSMenuItem) { store.undo(in: window) }
    @objc func zoomIn(_ item: NSMenuItem) { window.zoomIn() }
    @objc func zoomOut(_ item: NSMenuItem) { window.zoomOut() }
    @objc func showActualSize(_ item: NSMenuItem) { window.showActualSize() }
    @objc func toggleReminders(_ item: NSMenuItem) { Task { await store.setReminding(!store.isReminding) } }
    func validateMenuItem(_ item: NSMenuItem) -> Bool {
        switch item.action {
        case #selector(undo(_:)): return store.canUndo(in: window)
        case #selector(toggleReminders(_:)):
            item.state = store.isReminding ? .on : .off
            return true
        case #selector(zoomIn(_:)): return window.canZoomIn
        case #selector(zoomOut(_:)), #selector(showActualSize(_:)): return window.canZoomOut
        default: return true
        }
    }
    @objc func run(_ item: NSMenuItem) {
        if let command = AppStore.Command(rawValue: item.tag) { store.perform(command) }
    }
}
let commands = CommandTarget()
undoItem.target = commands
if store.canRemind {
    let item = NSMenuItem(
        title: "Remind Me at the Time of Each Action", action: #selector(CommandTarget.toggleReminders(_:)), keyEquivalent: "")
    item.target = commands
    appMenu.insertItem(item, at: 0)
    appMenu.insertItem(.separator(), at: 1)
}
let goMenu = NSMenu(title: "Go")
for (title, command, key) in [
    ("Focus Zone", AppStore.Command.focus, "1"), ("Alignment Zone", .alignment, "2"), ("Cycles", .cycles, "3"),
    ("Knowledge", .knowledge, "4"), ("Search", .search, "f"), ("New Action", .newAction, "n"),
] {
    let item = goMenu.addItem(withTitle: title, action: #selector(CommandTarget.run(_:)), keyEquivalent: key)
    (item.target, item.tag) = (commands, command.rawValue)
}
let viewMenu = NSMenu(title: "View")
for (title, action, key) in [
    ("Zoom In", #selector(CommandTarget.zoomIn(_:)), "+"), ("Zoom Out", #selector(CommandTarget.zoomOut(_:)), "-"),
    ("Actual Size", #selector(CommandTarget.showActualSize(_:)), "0"),
    // ⌘+ without Shift, where + is over =.
    ("Zoom In", #selector(CommandTarget.zoomIn(_:)), "="),
] {
    let item = viewMenu.addItem(withTitle: title, action: action, keyEquivalent: key)
    item.target = commands
    (item.isHidden, item.allowsKeyEquivalentWhenHidden) = (key == "=", true)
}
viewMenu.addItem(.separator())
let themeItem = viewMenu.addItem(withTitle: "Switch Light and Dark", action: #selector(CommandTarget.run(_:)), keyEquivalent: "L")
(themeItem.target, themeItem.tag) = (commands, AppStore.Command.theme.rawValue)
for submenu in [viewMenu, goMenu] {
    let item = NSMenuItem()
    item.submenu = submenu
    menu.addItem(item)
}

/// As with the theme, what a scenario names is not kept.
let savedZoom = Zoom(percent: UserDefaults.standard.integer(forKey: "zoom"))
let window = ZoomWindow(RootView(store: store), zoom: options.zoom ?? savedZoom) { zoom in
    if options.zoom == nil { UserDefaults.standard.set(zoom.percent, forKey: "zoom") }
}
window.title = Installed.name
window.appearance = NSAppearance(named: (options.theme ?? savedTheme) == .light ? .aqua : .darkAqua)
window.delegate = delegate
themedWindow = window

if options.background { window.orderBack(nil) } else {
    window.makeKeyAndOrderFront(nil)
    app.activate()
}

let keys = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
    MainActor.assumeIsolated { store.handle(event) } ? nil : event
}

Task {
    await store.load()
    if let file = options.screenTimes {
        do { try await timeScreens(of: store, in: window, to: file) } catch {
            FileHandle.standardError.write(Data("error: \(error)\n".utf8))
            exit(1)
        }
        exit(0)
    }
    while true {
        try? await Task.sleep(for: .seconds(1))
        await store.tick()
    }
}

// What ends the app from outside, such as a script, saves too.
signal(SIGTERM, SIG_IGN)
let endSource = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .main)
endSource.setEventHandler { MainActor.assumeIsolated { app.terminate(nil) } }
endSource.resume()

var signalSource: (any DispatchSourceSignal)?, scrollSource: (any DispatchSourceSignal)?
if let url = options.snapshot {
    signal(SIGUSR1, SIG_IGN)
    let source = DispatchSource.makeSignalSource(signal: SIGUSR1, queue: .main)
    source.setEventHandler {
        MainActor.assumeIsolated {
            guard let view = window.contentView, let image = view.bitmapImageRepForCachingDisplay(in: view.bounds)
            else { return }
            view.cacheDisplay(in: view.bounds, to: image)
            // In sRGB, the design's color space, and not the display's.
            try? image.converting(to: .sRGB, renderingIntent: .default)?.representation(using: .png, properties: [:])?.write(to: url, options: .atomic)
        }
    }
    source.resume()
    signalSource = source

    // macOS scrolls no window on another Space from outside, so the app does it.
    // `file.png.scroll` says where, from the bottom left of the window, and how far: "x y dx dy".
    signal(SIGUSR2, SIG_IGN)
    let scroll = DispatchSource.makeSignalSource(signal: SIGUSR2, queue: .main)
    scroll.setEventHandler {
        MainActor.assumeIsolated {
            let numbers = (try? String(contentsOf: url.appendingPathExtension("scroll"), encoding: .utf8))?
                .split(separator: " ").compactMap { Double($0) } ?? []
            guard numbers.count == 4, let view = window.contentView else { return }
            let point = NSPoint(x: numbers[0], y: view.isFlipped ? view.bounds.height - numbers[1] : numbers[1])
            @MainActor func inner(_ next: NSView) -> NSScrollView? {
                guard !next.isHidden, next.convert(next.bounds, to: view).contains(point) else { return nil }
                return next.subviews.reversed().compactMap { inner($0) }.first ?? next as? NSScrollView
            }
            guard let area = inner(view) else { return }
            var bounds = area.contentView.bounds
            // The content can be magnified.
            let far = CGSize(width: numbers[2] / window.zoom.factor, height: numbers[3] / window.zoom.factor)
            bounds.origin.x += far.width
            bounds.origin.y += area.contentView.isFlipped ? far.height : -far.height
            area.contentView.scroll(to: area.contentView.constrainBoundsRect(bounds).origin)
            area.reflectScrolledClipView(area.contentView)
        }
    }
    scroll.resume()
    scrollSource = scroll
}

app.run()
