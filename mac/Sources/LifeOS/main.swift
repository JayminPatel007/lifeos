import AppKit
import LifeOSDomain
import LifeOSServer
import LifeOSUI
import SwiftUI

/// LifeOS [--server ip:port] [--today YYYY-MM-DD] [--theme dark|light] [--background] [--snapshot file.png]
///
/// `--today` fixes the date, `--background` never takes focus, and
/// `--snapshot` writes the window's content on SIGUSR1. Scenarios use these.
struct Options {
    var host = "127.0.0.1", port = 50051
    var today: Day?
    var theme: Theme?
    var background = false
    var snapshot: URL?

    init?(_ arguments: [String]) {
        var rest = arguments[...]
        while let flag = rest.popFirst() {
            if flag == "--background" { background = true; continue }
            guard let value = rest.popFirst() else { return nil }
            switch flag {
            case "--server":
                let parts = value.split(separator: ":")
                guard parts.count == 2, let port = Int(parts[1]) else { return nil }
                (host, self.port) = (String(parts[0]), port)
            case "--today":
                guard let day = Day(iso: value) else { return nil }
                today = day
            case "--theme":
                guard ["dark", "light"].contains(value) else { return nil }
                theme = value == "light" ? .light : .dark
            case "--snapshot": snapshot = URL(fileURLWithPath: value)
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

guard let options = Options(Array(CommandLine.arguments.dropFirst())) else {
    FileHandle.standardError.write(
        Data("usage: LifeOS [--server ip:port] [--today YYYY-MM-DD] [--theme dark|light]\n".utf8))
    exit(1)
}

@MainActor final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationShouldTerminateAfterLastWindowClosed(_ app: NSApplication) -> Bool { true }
}

let app = NSApplication.shared
let delegate = AppDelegate()
app.delegate = delegate
app.setActivationPolicy(options.background ? .accessory : .regular)

// Without an Edit menu, copy, paste and undo do nothing in a text field.
let menu = NSMenu()
let appMenu = NSMenu(), editMenu = NSMenu(title: "Edit")
appMenu.addItem(withTitle: "Quit LifeOS", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
for (title, action, key) in [
    ("Undo", Selector(("undo:")), "z"), ("Redo", Selector(("redo:")), "Z"), ("Cut", #selector(NSText.cut(_:)), "x"),
    ("Copy", #selector(NSText.copy(_:)), "c"), ("Paste", #selector(NSText.paste(_:)), "v"),
    ("Select All", #selector(NSText.selectAll(_:)), "a"),
] { editMenu.addItem(withTitle: title, action: action, keyEquivalent: key) }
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
let store = DayStore(repository: repository, theme: options.theme ?? .dark) { fixedToday ?? localToday() }

let window = NSWindow(
    contentRect: NSRect(origin: .zero, size: RootView.windowSize),
    styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
window.title = "LifeOS"
window.contentView = NSHostingView(rootView: RootView(store: store))
window.setContentSize(RootView.windowSize)
window.contentMinSize = RootView.windowSize
window.appearance = NSAppearance(named: options.theme == .light ? .aqua : .darkAqua)
window.center()

if options.background { window.orderBack(nil) } else {
    window.makeKeyAndOrderFront(nil)
    app.activate()
}

Task {
    await store.load()
    while true {
        try? await Task.sleep(for: .seconds(1))
        await store.tick()
    }
}

var signalSource: (any DispatchSourceSignal)?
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
}

app.run()
