import LifeOSDomain

/// The keys of a command, and what they do.
public struct Shortcut: Hashable, Sendable {
    /// As a menu item takes it: with ⌘, and a capital letter is one with ⇧.
    public let key: String
    /// Goes on from the keys in a hint, such as "opens Knowledge".
    let does: String
    /// The keys of the list of Actions work without ⌘.
    var hasCommand = true
    /// As a menu shows it.
    var text: String {
        guard hasCommand else { return key }
        return (key != key.lowercased() ? "⇧⌘" : "⌘") + (key == "-" ? "−" : key.uppercased())
    }
}

/// Something the app can do from any screen. The menus and the palette have it from one table,
/// `AppStore.commands(in:)`, so that a shortcut cannot differ between them.
public struct PaletteCommand: Identifiable {
    public enum ID: Hashable, Sendable {
        case palette
        case endOfDay, weeklyReview, annualReview
        case today, week, duoCycle, year, trackers, overview, principles, topics, neuroBits, people, remembrance
        case focus, alignment, cycles, knowledge, aspiration(RecordID<LifeAspiration>), lastDuoCycle
        case newAction, newRoutine, newDuoCycle, newTopic, newNeuroBit, newPerson
        case search, theme, zen, zoomIn, zoomOut, actualSize, reminders, extensions
        /// What the keys of the list do to the selected Actions.
        case complete, openMenu, move, drop
        /// Looks for what is typed in the palette.
        case searchFor
    }
    /// The headings of the palette.
    enum Group: String, CaseIterable { case reflect = "Reflect and review", goTo = "Go to", new = "New", app = "App" }

    public let id: ID
    let group: Group
    let title: String
    /// What its menu item says, when that is something else.
    var itemTitle: String?
    var alsoFoundBy: [String] = []
    public var shortcut: Shortcut?
    /// Whether it has something to act on.
    public var applies = true
    /// Whether the palette has a row for it.
    var isListed = true
    /// Its menu item has a check mark.
    public var isOn = false
    /// Off while the server is away.
    var saves = false
    /// It leaves the open screen and its forms as they are.
    var keepsScreen = false
    let run: @MainActor () -> Void

    public var menuTitle: String { itemTitle ?? title }
}

extension AppStore.Zone {
    var command: PaletteCommand.ID {
        switch self {
        case .focus: .focus
        case .alignment: .alignment
        case .cycles: .cycles
        case .knowledge: .knowledge
        }
    }
}

extension AppStore {
    /// Every command there is now, in the order of the palette. `window` is the one that zooms.
    private func commands(in window: ZoomWindow?) -> [PaletteCommand] {
        reviews + places + makers + forTheApp(in: window) + forTheSelection + [
            PaletteCommand(
                id: .palette, group: .app, title: "Command Palette…",
                shortcut: .init(key: "P", does: "opens the command palette"), isListed: false
            ) { self.togglePalette(in: window) }
        ]
    }

    private var reviews: [PaletteCommand] {
        [
            PaletteCommand(
                id: .endOfDay, group: .reflect, title: "Open End of day", alsoFoundBy: ["reflect", "journal", "trackers", "log"]
            ) {
                // A coming day has none.
                self.go(.day(min(self.day, self.today)))
                self.isEndOfDayOpen = true
            },
            PaletteCommand(id: .weeklyReview, group: .reflect, title: "Open the weekly review", alsoFoundBy: ["notes"]) {
                if case .week = self.place { self.go(self.place) } else { self.openWeek() }
                self.openReview()
            },
            PaletteCommand(id: .annualReview, group: .reflect, title: "Open the annual review", alsoFoundBy: ["yearly"]) {
                switch self.place {
                case .year(let year), .annualReview(let year): self.go(.annualReview(year))
                default: self.go(.annualReview(self.today.year))
                }
            },
        ]
    }

    private var places: [PaletteCommand] {
        func place(_ id: PaletteCommand.ID, _ name: String, _ place: Place, _ alsoFoundBy: [String] = []) -> PaletteCommand {
            PaletteCommand(id: id, group: .goTo, title: "Go to \(name)", alsoFoundBy: alsoFoundBy) { self.go(place) }
        }
        func zone(_ id: PaletteCommand.ID, _ zone: Zone, _ key: String) -> PaletteCommand {
            PaletteCommand(
                id: id, group: .goTo, title: "Go to \(zone.rawValue)", itemTitle: zone.rawValue, shortcut: .init(key: key, does: "opens \(zone.rawValue)")
            ) { self.open(zone) }
        }
        let aspirations = life?.alignment.aspirations.filter(\.isActive) ?? [], last = life?.pastDuoCycles.last
        return [
            place(.today, "today", .day(today), ["day"]),
            PaletteCommand(id: .week, group: .goTo, title: "Go to Week", alsoFoundBy: ["priorities"]) { self.openWeek() },
            place(.duoCycle, "DuoCycle", .duoCycle, ["priorities"]),
            place(.year, "Year", .year(today.year)),
            place(.trackers, "Trackers", .trackers(), ["habits"]),
            place(.overview, "Overview", .overview, ["pillars", "purpose", "upkeep"]),
            place(.principles, "Guiding Principles", .principles()),
            place(.topics, "Topics", .topics),
            place(.neuroBits, "NeuroBits", .neuroBits, ["media", "notes", "documents"]),
            place(.people, "People", .people, ["contacts"]),
            place(.remembrance, "Remembrance", .remembrance(today.year), ["notables"]),
            zone(.focus, .focus, "1"), zone(.alignment, .alignment, "2"), zone(.cycles, .cycles, "3"), zone(.knowledge, .knowledge, "4"),
        ] + aspirations.map { place(.aspiration($0.id), $0.title, .aspiration($0.id), ["life aspiration"]) }
            + [
                PaletteCommand(
                    id: .lastDuoCycle, group: .goTo, title: "Open the last DuoCycle", alsoFoundBy: ["review"], applies: last != nil
                ) {
                    guard let last else { return }
                    self.open(.init(item: .duoCycleReview(last.id, from: last.start), title: ""))
                }
            ]
    }

    /// Each opens the screen that has its button, so that what you made is in front of you after the form.
    private var makers: [PaletteCommand] {
        func maker(_ id: PaletteCommand.ID, _ name: String, _ alsoFoundBy: [String], on place: Place, _ form: Dialog) -> PaletteCommand {
            PaletteCommand(id: id, group: .new, title: "New \(name)", alsoFoundBy: ["add"] + alsoFoundBy, saves: true) {
                self.go(place)
                self.dialog = form
            }
        }
        return [
            PaletteCommand(
                id: .newAction, group: .new, title: "New Action", alsoFoundBy: ["add", "task", "todo"], shortcut: .init(key: "n", does: "starts a new Action"), saves: true
            ) { self.planAction() },
            maker(.newRoutine, "Routine", ["habit"], on: .overview, .routine(nil, editing: nil)),
            maker(.newDuoCycle, "DuoCycle", ["plan"], on: .duoCycle, .duoCycle(editing: nil)),
            maker(.newTopic, "Topic", [], on: .topics, .topic(editing: nil, title: "")),
            maker(.newNeuroBit, "NeuroBit", ["note", "media"], on: .neuroBits, .neuroBit(editing: nil, topics: [], title: "")),
            maker(.newPerson, "person", ["contact"], on: .people, .person(editing: nil, name: "")),
        ]
    }

    private func forTheApp(in window: ZoomWindow?) -> [PaletteCommand] {
        let (canZoomIn, canZoomOut) = (window?.canZoomIn == true, window?.canZoomOut == true)
        return [
            PaletteCommand(id: .search, group: .app, title: "Search", alsoFoundBy: ["find"], shortcut: .init(key: "f", does: "searches")) { self.startSearch() },
            PaletteCommand(
                id: .theme, group: .app, title: "Switch to \(theme.isDark ? "light" : "dark")", itemTitle: "Switch Light and Dark",
                alsoFoundBy: ["theme", "mode", "appearance"], shortcut: .init(key: "L", does: "switches between light and dark"), keepsScreen: true
            ) { self.switchTheme() },
            PaletteCommand(
                id: .zen, group: .app, title: "Turn zen mode \(isZen ? "off" : "on")", itemTitle: "Zen Mode",
                alsoFoundBy: ["focus", "distraction", "quiet"], isOn: isZen, keepsScreen: true
            ) { self.isZen.toggle() },
            PaletteCommand(
                id: .zoomIn, group: .app, title: "Zoom in", itemTitle: "Zoom In", alsoFoundBy: ["larger"], shortcut: .init(key: "+", does: "zooms in"),
                applies: canZoomIn, keepsScreen: true
            ) { window?.zoomIn() },
            PaletteCommand(
                id: .zoomOut, group: .app, title: "Zoom out", itemTitle: "Zoom Out", alsoFoundBy: ["smaller"], shortcut: .init(key: "-", does: "zooms out"),
                applies: canZoomOut, keepsScreen: true
            ) { window?.zoomOut() },
            PaletteCommand(
                id: .actualSize, group: .app, title: "Actual size", itemTitle: "Actual Size", alsoFoundBy: ["reset"],
                shortcut: .init(key: "0", does: "shows the actual size"), applies: canZoomOut, keepsScreen: true
            ) { window?.showActualSize() },
            PaletteCommand(
                id: .reminders, group: .app, title: "Turn reminders \(isReminding ? "off" : "on")", alsoFoundBy: ["notifications"],
                applies: canRemind, keepsScreen: true
            ) { Task { await self.setReminding(!self.isReminding) } },
            PaletteCommand(
                id: .extensions, group: .app, title: "Extensions…", alsoFoundBy: ["plugins", "shortcut hints", "settings"]
            ) {
                self.closePanels()
                self.dialog = .extensions
            },
        ]
    }

    private var forTheSelection: [PaletteCommand] {
        let isSeveral = selected?.isSeveral == true, action = plan?.actions.first { $0.id == selection }
        func key(_ name: String, _ does: String) -> Shortcut { Shortcut(key: name, does: does, hasCommand: false) }
        return [
            PaletteCommand(
                id: .complete, group: .app, title: "Complete", shortcut: key("Space", "completes the selected Action"),
                applies: action != nil, isListed: false, saves: true
            ) {
                Task { if isSeveral { await self.completeSelected() } else if let action { await self.toggleDone(action) } }
            },
            PaletteCommand(
                id: .openMenu, group: .app, title: "Open the menu", shortcut: key("Return", "opens the menu of the selected Action"),
                applies: action.map(hasMenu) == true, isListed: false, saves: true
            ) { _ = self.openMenuOfSelection() },
            PaletteCommand(
                id: .move, group: .app, title: "Move to…", shortcut: key("Return", "moves the selected Actions"),
                applies: isSeveral && canPlanSelected, isListed: false, saves: true
            ) { self.askToMoveSelected() },
            PaletteCommand(
                id: .drop, group: .app, title: "Drop", shortcut: key("Delete", "drops the selected Action"),
                applies: action.map(hasMenu) == true, isListed: false, saves: true
            ) {
                Task { if isSeveral { await self.dropSelected() } else if let action { await self.apply(.drop(on: self.today), to: action.id) } }
            },
        ]
    }

    /// `nil` when what it is about has gone.
    public func command(_ id: PaletteCommand.ID, in window: ZoomWindow?) -> PaletteCommand? {
        commands(in: window).first { $0.id == id }
    }

    /// Does what a menu item says, unless a form has to be answered first.
    public func perform(_ id: PaletteCommand.ID, in window: ZoomWindow?) {
        guard let command = command(id, in: window), command.keepsScreen || mayLeaveForm() else { return }
        command.run()
        didByHand(id)
    }

    // MARK: The palette

    /// What the open palette lists: every command, or the ones that fit what is typed, best first.
    var paletteCommands: [PaletteCommand] {
        guard let palette else { return [] }
        let all = commands(in: paletteKeyboard?.window).filter { $0.applies && $0.isListed }
        guard palette.isTyped else { return all }
        return CommandMatch.find(palette.text, in: all, title: \.title, alsoFoundBy: \.alsoFoundBy) + [
            PaletteCommand(id: .searchFor, group: .app, title: "Search for “\(palette.text)”") {
                self.startSearch()
                self.search = palette.text
            }
        ]
    }
    /// The row that Return runs. Before anything is typed there is none, so that Return does nothing by accident.
    var highlighted: PaletteCommand? { highlighted(in: paletteCommands) }
    func highlighted(in commands: [PaletteCommand]) -> PaletteCommand? {
        commands.first { $0.id == palette?.highlighted } ?? (palette?.isTyped == true ? commands.first : nil)
    }
    func moveHighlight(_ step: Int) {
        let commands = paletteCommands
        let index = highlighted(in: commands).flatMap { now in commands.firstIndex { $0.id == now.id } }
        palette?.highlighted = commands[index.map { min(max($0 + step, 0), commands.count - 1) } ?? (step > 0 ? 0 : commands.count - 1)].id
    }
    func canRun(_ command: PaletteCommand) -> Bool { !command.saves || !isUnreachable }
    /// Closes the palette first, so that a command that asks for the keyboard gets it last.
    func run(_ command: PaletteCommand) {
        guard canRun(command) else { return }
        closePalette()
        command.run()
        // Also after Return, because its own keys are fewer.
        teach(command.id)
    }
}
