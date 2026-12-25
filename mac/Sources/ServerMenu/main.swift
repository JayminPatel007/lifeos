import AppKit
import LifeOSServer
import ServerSupervision

// The menu bar icon of an installed LifeOS. It runs the server, so the icon
// and the server start and stop together. launchd starts it at login.
// It also backs up the data, once a day and when the user asks, copies the backups
// to a second folder, and restores a backup. lifeos can ask for the same. See BackupCalls.
//
// ServerMenu --version-running prints the version that answers, for deploy.sh.
// ServerMenu --copy-backups <folder> is how this program copies them. See Copying.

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

if CommandLine.arguments.count == 3, CommandLine.arguments[1] == "--copy-backups" {
    let copying = Copying.run(from: installation.backups(), to: URL(fileURLWithPath: CommandLine.arguments[2]))
    print(String(decoding: try JSONEncoder().encode(copying), as: UTF8.self))
    exit(0)
}

@MainActor final class ServerMenu: NSObject, NSApplicationDelegate, NSMenuDelegate, NSMenuItemValidation,
    NSOpenSavePanelDelegate
{
    /// What this program does with the data. It does one thing at a time.
    private enum Work { case none, saving(Task<Result<Backup, Failure>, Never>), restoring(Task<Restored, Never>) }

    private let installation: Installation
    private let host: Host
    private let icon = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    private let state = NSMenuItem(title: "", action: nil, keyEquivalent: "")
    private let lastBackup = NSMenuItem(title: "", action: nil, keyEquivalent: "")
    private let copyState = NSMenuItem(title: "", action: nil, keyEquivalent: "")
    private let backUpNow = NSMenuItem(title: "", action: #selector(backUpByHand), keyEquivalent: "")
    private let restoreItem = NSMenuItem(title: "Restore", action: nil, keyEquivalent: "")
    private let restoreMenu = NSMenu()
    private var supervision = Supervision() { didSet { show() } }
    private var schedule = BackupSchedule()
    private var backups: [Backup] = []
    private var work = Work.none {
        didSet {
            show()
            listBackups()
            icon.menu?.update()
        }
    }
    /// nil when the user wants no second copy.
    private var secondCopy = SecondCopy(from: .standard) {
        didSet {
            SecondCopy.save(secondCopy, in: .standard)
            show()
        }
    }
    /// What copies now, by the folder it copies to. One that hangs keeps others from starting for the same folder only.
    private var copying: [URL: Task<Void, Never>] = [:]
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
        menu.addItem(copyState)
        backUpNow.target = self
        menu.addItem(backUpNow)
        restoreItem.submenu = restoreMenu
        menu.addItem(restoreItem)
        for (title, action) in [
            ("Show Backups", #selector(showBackups)), ("Also Copy Backups To…", #selector(chooseSecondCopy)),
        ] { menu.addItem(withTitle: title, action: action, keyEquivalent: "").target = self }
        menu.addItem(.separator())
        menu.addItem(withTitle: "Stop Server and Quit", action: #selector(quit), keyEquivalent: "").target = self
        icon.menu = menu
        backups = installation.backups()
        show()
        watch()
        BackupCalls(menu: self, installation: installation).answer()

        // launchd stops this program with SIGTERM.
        signal(SIGTERM, SIG_IGN)
        let source = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .main)
        source.setEventHandler { MainActor.assumeIsolated { self.quit() } }
        source.resume()
        signals = source
    }

    /// Looks at the server until it is cancelled. What watched before ends first, so only one at a time starts a server.
    private func watch(restarting: Bool = false) {
        let last = watching
        last?.cancel()
        supervision = Supervision()
        watching = Task {
            await last?.value
            if restarting { await host.stopServer() }
            while !Task.isCancelled {
                let look = await host.look()
                guard !Task.isCancelled else { return }
                let step = supervision.next(after: look)
                if case .healthy = look { backUpIfDue() }
                copyIfDue()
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

    /// nil while another backup or a restore runs
    @discardableResult
    private func backUp(_ reason: Backup.Reason) -> Task<Result<Backup, Failure>, Never>? {
        guard case .none = work else { return nil }
        let save = Task {
            let result: Result<Backup, Failure>
            do throws(Failure) {
                result = .success(try await host.save(reason))
                schedule.made(at: .now)
            } catch {
                result = .failure(error)
                schedule.failed(error.reason, at: .now)
            }
            backups = installation.backups()
            work = .none
            return result
        }
        work = .saving(save)
        return save
    }

    /// As **Back Up Now** does. It goes on to its end when the caller does not wait for it.
    func backUp() async throws(Failure) -> Backup {
        guard let save = backUp(.manual) else { throw Failure(reason: busy ?? "try again") }
        return try await save.value.get()
    }

    /// Why it cannot start a backup or a restore now
    private var busy: String? {
        switch work {
        case .none: nil
        case .saving: "LifeOS is making a backup. Try again in a moment"
        case .restoring: "LifeOS is restoring a backup. Try again when it is done"
        }
    }

    /// Nothing waits for the copies, so neither the watching nor a backup is slower with a slow disk.
    private func copyIfDue() {
        if case .restoring = work { return }
        guard let copy = secondCopy, copying[copy.folder] == nil, copy.isDue(now: .now, backups: backups) else { return }
        let folder = copy.folder, known = backups
        /// Unless the user chose another folder meanwhile
        func ended(_ problem: String?, newest: String? = nil) {
            guard secondCopy?.folder == folder else { return }
            let newest = newest.flatMap {
                Backup(file: installation.backupFolder.appending(path: $0), calendar: .ofBackups)
            }
            if let problem {
                secondCopy?.failed(problem, newest: newest, at: .now, of: known)
            } else {
                secondCopy?.copied(newest: newest, at: .now, of: known)
            }
        }
        copying[folder] = Task {
            let limit = Task {
                try await Task.sleep(for: .seconds(300), clock: .suspending)
                ended("“\(folder.lastPathComponent)” does not answer")
                copying[folder]?.cancel()
            }
            let result: Result<Copying, Failure>
            do throws(Failure) { result = .success(try await host.copyBackups(to: folder)) } catch { result = .failure(error) }
            limit.cancel()
            copying[folder] = nil
            if Task.isCancelled { return }
            switch result {
            case .success(let copying): ended(copying.problem, newest: copying.newest)
            case .failure(let failure): ended(failure.reason)
            }
        }
    }

    private func stopCopying() { copying.values.forEach { $0.cancel() } }

    /// Asks the user on this Mac, whoever wants it, and goes back to the backup in `file`.
    /// It goes on to its end when the caller does not wait for it.
    func restore(_ file: URL) async -> Restored {
        if let busy { return .failed(busy) }
        let restore = Task { await askAndRestore(file) }
        work = .restoring(restore)
        stopCopying()
        let result = await restore.value
        backups = installation.backups()
        work = .none
        return result
    }

    private func askAndRestore(_ file: URL) async -> Restored {
        guard await isSure(of: file) else { return .cancelled }
        let app = OpenApp(at: installation.app)
        switch await app.close() {
        case .closed: break
        case .staysOpen: return .cancelled
        case .tooSlow:
            return .failed("\(installation.name) is still open, so your data has not changed. Quit it, then try again")
        }
        // Otherwise it would start the server in the middle.
        watching?.cancel()
        await watching?.value
        let result: Restored
        do throws(Failure) { result = .back(before: try await host.restore(file)) } catch { result = .failed(error.reason) }
        // Only quitting cancels this.
        if Task.isCancelled { return result }
        watch()
        await waitForServer()
        if app.isOpen, !Task.isCancelled { openApp() }
        return result
    }

    /// No answer for 5 minutes is a no, because the backups wait for it.
    private func isSure(of file: URL) async -> Bool {
        let alert = NSAlert()
        alert.messageText = "Go back to \(title(of: file))?"
        alert.informativeText = """
            What you entered since then leaves \(installation.name). A backup of how it is now is made first, so you can \
            come back to it.
            """
        if file.deletingLastPathComponent().path != installation.backupFolder.path {
            alert.informativeText += "\n\nThe backup is \(readable(file.path))"
        }
        alert.addButton(withTitle: "Cancel")
        alert.addButton(withTitle: "Restore")
        let before = NSWorkspace.shared.frontmostApplication
        let answer = Task { await Question(alert).ask() }
        let limit = Task {
            try await Task.sleep(for: .seconds(300), clock: .suspending)
            answer.cancel()
        }
        defer {
            limit.cancel()
            // The keyboard goes back to where it was, such as to LifeOS after Cancel.
            if NSApp.isActive { before?.activate(from: .current) }
        }
        return await withTaskCancellationHandler { await answer.value == 1 } onCancel: { answer.cancel() }
    }

    /// The app would say that it cannot reach the server. A server that does not come up shows in the icon.
    private func waitForServer() async {
        let start = ContinuousClock.now
        while ContinuousClock.now - start < .seconds(30), !Task.isCancelled {
            if case .running = supervision.status { return }
            try? await Task.sleep(for: .milliseconds(50))
        }
    }

    /// With short paths
    func readable(_ reason: String) -> String {
        reason.replacing("\(NSHomeDirectory())/Library/Mobile Documents/com~apple~CloudDocs", with: "iCloud Drive")
            .replacing(NSHomeDirectory(), with: "~")
    }

    /// "Fri 26 Dec, 09:12", or the name of a file that LifeOS did not name
    private func title(of file: URL) -> String {
        Backup(file: file, calendar: .ofBackups)?.time(now: .now, calendar: .ofBackups) ?? file.lastPathComponent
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
        if case .restoring = work {
            (symbol, text) = ("mountain.2", "Restoring…")
            state.title = text
        }
        guard icon.button?.toolTip != "\(installation.name): \(text)" else { return }
        icon.button?.toolTip = "\(installation.name): \(text)"
        icon.button?.image = NSImage(systemSymbolName: symbol, accessibilityDescription: "\(installation.name): \(text)")
    }

    private func showBackupState() {
        // "What is wrong. What to do"
        let problem = schedule.problem.map(readable)?.split(separator: ". ", maxSplits: 1)
        if let problem {
            lastBackup.title = "Backup failed: \(problem[0])"
        } else {
            lastBackup.title = "Last backup: \(backups.first?.age(now: .now, calendar: .ofBackups) ?? "none yet")"
        }
        lastBackup.subtitle = problem?.dropFirst().first.map(String.init)
        copyState.isHidden = secondCopy == nil
        copyState.title = secondCopy?.title(now: .now, backups: backups, calendar: .ofBackups) ?? ""
        copyState.subtitle = secondCopy?.problem.map(readable)
        if case .saving = work { backUpNow.title = "Backing up…" } else { backUpNow.title = "Back Up Now" }
        // macOS asks validateMenuItem only about items without a menu of their own.
        if case .none = work { restoreItem.isEnabled = true } else { restoreItem.isEnabled = false }
    }

    func menuNeedsUpdate(_: NSMenu) {
        backups = installation.backups()
        showBackupState()
        listBackups()
    }

    private func listBackups() {
        restoreMenu.removeAllItems()
        for backup in Backup.offered(from: backups) {
            let item = NSMenuItem(
                title: backup.title(now: .now, calendar: .ofBackups), action: #selector(restoreListed), keyEquivalent: "")
            (item.target, item.representedObject) = (self, backup.file)
            restoreMenu.addItem(item)
        }
        if !backups.isEmpty { restoreMenu.addItem(.separator()) }
        restoreMenu.addItem(withTitle: "Choose a File…", action: #selector(restoreFile), keyEquivalent: "").target = self
        restoreMenu.update()
    }

    func validateMenuItem(_ item: NSMenuItem) -> Bool {
        switch (work, item.action) {
        case (.none, _): true
        case (_, #selector(backUpByHand)), (_, #selector(restoreListed)), (_, #selector(restoreFile)): false
        case (.restoring, #selector(restart)): false
        default: true
        }
    }

    @objc private func backUpByHand() { backUp(.manual) }

    @objc private func restoreListed(_ item: NSMenuItem) {
        if let file = item.representedObject as? URL { restoreAndTell(file) }
    }

    @objc private func restoreFile() {
        let panel = NSOpenPanel()
        panel.message = "Choose a backup of LifeOS"
        panel.directoryURL = installation.backupFolder
        NSApp.activate()
        panel.begin { answer in
            if answer == .OK, let file = panel.url { self.restoreAndTell(file) }
        }
    }

    private func restoreAndTell(_ file: URL) {
        Task { await tell(await restore(file), of: file) }
    }

    /// Says on the screen how a restore ended.
    func tell(_ result: Restored, of file: URL) async {
        let alert = NSAlert()
        switch result {
        case .cancelled: return
        case .back(let before):
            alert.messageText = "\(installation.name) is back to \(title(of: file))"
            alert.informativeText = "How it was before is in the list as “\(before.title(now: .now, calendar: .ofBackups))”."
        case .failed(let reason):
            alert.alertStyle = .warning
            alert.messageText = "\(installation.name) did not go back to \(title(of: file))"
            alert.informativeText = readable(reason.prefix(1).uppercased() + reason.dropFirst() + ".")
        }
        alert.addButton(withTitle: "OK")
        _ = await Question(alert).ask()
    }

    @objc private func showBackups() {
        try? FileManager.default.createDirectory(at: installation.backupFolder, withIntermediateDirectories: true)
        NSWorkspace.shared.open(installation.backupFolder)
    }

    /// Asks for the folder. When there is one already, it shows that first.
    @objc private func chooseSecondCopy() {
        guard let folder = secondCopy?.folder else { return chooseFolder() }
        let alert = NSAlert()
        alert.messageText = "Backups are also copied to “\(folder.lastPathComponent)”"
        alert.informativeText = """
            \(readable(folder.path))
            LifeOS does not encrypt the files. If you stop copying, those that are there stay.
            """
        for title in ["OK", "Change", "Stop Copying"] { alert.addButton(withTitle: title) }
        Task {
            switch await Question(alert).ask() {
            case 1: chooseFolder()
            case 2: useSecondCopy(nil)
            default: break
            }
        }
    }

    /// Choosing it in this panel is also what lets this program write there, in this release and in later ones.
    private func chooseFolder() {
        let panel = NSOpenPanel()
        (panel.canChooseFiles, panel.canChooseDirectories, panel.canCreateDirectories) = (false, true, true)
        panel.message = """
            Choose a folder for a copy of every backup, such as in iCloud Drive or on another disk.
            LifeOS does not encrypt the files, so whoever can open that folder can read them.
            """
        panel.prompt = "Copy Here"
        panel.delegate = self
        NSApp.activate()
        panel.begin { answer in
            if answer == .OK, let folder = panel.url { self.useSecondCopy(SecondCopy(folder: folder)) }
        }
    }

    /// There, no backup would ever lack a copy.
    func panel(_: Any, validate folder: URL) throws {
        let paths = [folder, installation.backupFolder].map { $0.resolvingSymlinksInPath().path }
        guard paths[0] == paths[1] else { return }
        throw CocoaError(.fileWriteUnknown, userInfo: [
            NSLocalizedDescriptionKey: "LifeOS keeps the backups in this folder already. Choose another one."
        ])
    }

    /// The watching starts to copy to it.
    private func useSecondCopy(_ copy: SecondCopy?) {
        stopCopying()
        secondCopy = copy
    }

    @objc private func openApp() {
        NSWorkspace.shared.openApplication(at: installation.app, configuration: .init())
    }

    @objc private func showLog() { NSWorkspace.shared.activateFileViewerSelecting([installation.log]) }

    @objc private func restart() { watch(restarting: true) }

    /// Ends a restore. Before the data is swapped, that leaves it as it was.
    @objc private func quit() {
        watching?.cancel()
        stopCopying()
        if case .restoring(let restore) = work { restore.cancel() }
        Task {
            // launchd ends this program 5 seconds after it asked. One that hangs does not keep the Mac from shutting down.
            try? await Task.sleep(for: .seconds(4))
            exit(0)
        }
        Task {
            await host.stopServer()
            switch work {
            case .none: break
            case .saving(let save):
                // Most take about a second.
                let limit = Task {
                    try await Task.sleep(for: .seconds(3))
                    save.cancel()
                }
                _ = await save.value
                limit.cancel()
            case .restoring(let restore): _ = await restore.value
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
