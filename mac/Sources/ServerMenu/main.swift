import AppKit
import LifeOSServer
import ServerSupervision

// The menu bar icon of an installed LifeOS. It runs the server, so the icon
// and the server start and stop together. launchd starts it at login.
//
// ServerMenu --version-running prints the version that answers, for deploy.sh.

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data("error: \(message)\n".utf8))
    exit(1)
}

guard let installation = Installation(.main) else { fail("run this from an app made by scripts/bundle.sh") }

if CommandLine.arguments.dropFirst().first == "--version-running" {
    let health = try ServerHealth(host: "127.0.0.1", port: installation.serverPort)
    guard case .healthy(let version) = await health.check() else { fail("the server is not healthy") }
    print(version)
    exit(0)
}

@MainActor final class ServerMenu: NSObject, NSApplicationDelegate {
    private let installation: Installation
    private let host: Host
    private let icon = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    private let state = NSMenuItem(title: "", action: nil, keyEquivalent: "")
    private var supervision = Supervision() { didSet { show(supervision.status) } }
    private var watching: Task<Void, Never>?
    private var signals: (any DispatchSourceSignal)?

    init(_ installation: Installation) throws {
        self.installation = installation
        host = try Host(installation)
    }

    func applicationDidFinishLaunching(_: Notification) {
        let menu = NSMenu()
        menu.addItem(state)
        menu.addItem(.separator())
        for (title, action) in [
            ("Open \(installation.name)", #selector(openApp)), ("Restart Server", #selector(restart)),
            ("Show Server Log", #selector(showLog)),
        ] { menu.addItem(withTitle: title, action: action, keyEquivalent: "").target = self }
        menu.addItem(.separator())
        menu.addItem(withTitle: "Stop Server and Quit", action: #selector(quit), keyEquivalent: "").target = self
        icon.menu = menu
        show(supervision.status)
        watch()

        // launchd stops this program with SIGTERM.
        signal(SIGTERM, SIG_IGN)
        let source = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .main)
        source.setEventHandler { MainActor.assumeIsolated { self.quit() } }
        source.resume()
        signals = source
    }

    private func watch() {
        watching = Task {
            while !Task.isCancelled {
                let step = supervision.next(after: await host.look())
                guard !Task.isCancelled else { return }
                do throws(Failure) { try await host.take(step) } catch { supervision.failed(error.reason) }
                try? await Task.sleep(for: .seconds(2))
            }
        }
    }

    private func show(_ status: Supervision.Status) {
        let (symbol, text) =
            switch status {
            case .starting(let what): ("mountain.2", "\(what)…")
            case .running(let version): ("mountain.2.fill", "Server \(version) is running")
            case .down(let reason): ("exclamationmark.triangle.fill", reason)
            }
        state.title = text
        guard icon.button?.toolTip != "\(installation.name): \(text)" else { return }
        icon.button?.toolTip = "\(installation.name): \(text)"
        icon.button?.image = NSImage(systemSymbolName: symbol, accessibilityDescription: "\(installation.name): \(text)")
    }

    @objc private func openApp() {
        NSWorkspace.shared.openApplication(at: installation.app, configuration: .init())
    }

    @objc private func showLog() { NSWorkspace.shared.activateFileViewerSelecting([installation.log]) }

    @objc private func restart() {
        let old = watching
        old?.cancel()
        supervision = Supervision()
        Task {
            await old?.value
            await host.stopServer()
            watch()
        }
    }

    @objc private func quit() {
        watching?.cancel()
        Task {
            await host.stopServer()
            exit(0)
        }
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let menu: ServerMenu
do { menu = try ServerMenu(installation) } catch { fail("\(error)") }
app.delegate = menu
app.run()
