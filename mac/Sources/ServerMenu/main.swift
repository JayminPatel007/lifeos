import AppKit
import LifeOSServer
import ServerSupervision

// The menu bar icon of an installed LifeOS. It runs the server, so the icon
// and the server start and stop together. launchd starts it at login.
// It also backs up the data, once a day and when the user asks.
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

@MainActor final class ServerMenu: NSObject, NSApplicationDelegate, NSMenuDelegate, NSMenuItemValidation {
    /// What this program does with the data. It does one thing at a time.
    private enum Work { case none, saving(Task<Void, Never>) }

    private let installation: Installation
    private let host: Host
    private let icon = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    private let state = NSMenuItem(title: "", action: nil, keyEquivalent: "")
    private let lastBackup = NSMenuItem(title: "", action: nil, keyEquivalent: "")
    private let backUpNow = NSMenuItem(title: "", action: #selector(backUpByHand), keyEquivalent: "")
    private var supervision = Supervision() { didSet { show() } }
    private var schedule = BackupSchedule()
    private var backups: [Backup] = []
    private var work = Work.none {
        didSet {
            show()
            icon.menu?.update()
        }
    }
    private var watching: Task<Void, Never>?
    private var signals: (any DispatchSourceSignal)?

    init(_ installation: Installation) throws {
        self.installation = installation
        host = try Host(installation)
    }

    func applicationDidFinishLaunching(_: Notification) {
        let menu = NSMenu()
        menu.delegate = self
        menu.addItem(state)
        menu.addItem(.separator())
        for (title, action) in [
            ("Open \(installation.name)", #selector(openApp)), ("Restart Server", #selector(restart)),
            ("Show Server Log", #selector(showLog)),
        ] { menu.addItem(withTitle: title, action: action, keyEquivalent: "").target = self }
        menu.addItem(.separator())
        menu.addItem(lastBackup)
        backUpNow.target = self
        menu.addItem(backUpNow)
        menu.addItem(withTitle: "Show Backups", action: #selector(showBackups), keyEquivalent: "").target = self
        menu.addItem(.separator())
        menu.addItem(withTitle: "Stop Server and Quit", action: #selector(quit), keyEquivalent: "").target = self
        icon.menu = menu
        show()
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
                let look = await host.look()
                let step = supervision.next(after: look)
                guard !Task.isCancelled else { return }
                if case .healthy = look { backUpIfDue() }
                do throws(Failure) { try await host.take(step) } catch { supervision.failed(error.reason) }
                try? await Task.sleep(for: .seconds(2))
            }
        }
    }

    /// It does not wait for the backup, so the watching goes on meanwhile.
    private func backUpIfDue() {
        // Looks into the folder only when the backups it knows of do not have today's.
        guard schedule.isDue(now: .now, backups: backups, calendar: .ofBackups) else { return }
        backups = installation.backups()
        if schedule.isDue(now: .now, backups: backups, calendar: .ofBackups) { backUp(.daily) }
    }

    private func backUp(_ reason: Backup.Reason) {
        guard case .none = work else { return }
        let save = Task {
            do throws(Failure) {
                try await host.save(reason)
                schedule.made(at: .now)
            } catch { schedule.failed(error.reason, at: .now) }
            backups = installation.backups()
            work = .none
        }
        work = .saving(save)
        cancel(save, after: .seconds(600))
    }

    /// Time that the Mac sleeps does not count.
    private func cancel(_ task: Task<Void, Never>, after limit: Duration) {
        Task {
            try? await Task.sleep(for: limit, clock: .suspending)
            task.cancel()
        }
    }

    private func show() {
        var (symbol, text) =
            switch supervision.status {
            case .starting(let what): ("mountain.2", "\(what)…")
            case .running(let version): ("mountain.2.fill", "Server \(version) is running")
            case .down(let reason): ("exclamationmark.triangle.fill", reason)
            }
        state.title = text
        showBackupState()
        if case .running = supervision.status, schedule.needsAttention(now: .now, backups: backups) {
            (symbol, text) = ("exclamationmark.triangle.fill", lastBackup.title)
        }
        guard icon.button?.toolTip != "\(installation.name): \(text)" else { return }
        icon.button?.toolTip = "\(installation.name): \(text)"
        icon.button?.image = NSImage(systemSymbolName: symbol, accessibilityDescription: "\(installation.name): \(text)")
    }

    private func showBackupState() {
        // "What is wrong. What to do"
        let problem = schedule.problem?.replacing(NSHomeDirectory(), with: "~").split(separator: ". ", maxSplits: 1)
        if let problem {
            lastBackup.title = "Backup failed: \(problem[0])"
        } else {
            lastBackup.title = "Last backup: \(backups.first?.age(now: .now, calendar: .ofBackups) ?? "none yet")"
        }
        lastBackup.subtitle = problem?.dropFirst().first.map(String.init)
        if case .saving = work { backUpNow.title = "Backing up…" } else { backUpNow.title = "Back Up Now" }
    }

    func menuNeedsUpdate(_: NSMenu) {
        backups = installation.backups()
        showBackupState()
    }

    func validateMenuItem(_ item: NSMenuItem) -> Bool {
        if case .saving = work { return item != backUpNow }
        return true
    }

    @objc private func backUpByHand() { backUp(.manual) }

    @objc private func showBackups() {
        try? FileManager.default.createDirectory(at: installation.backupFolder, withIntermediateDirectories: true)
        NSWorkspace.shared.open(installation.backupFolder)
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
            if case .saving(let save) = work {
                // Most take about a second. One that hangs does not keep the Mac from shutting down.
                cancel(save, after: .seconds(3))
                await save.value
            }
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
