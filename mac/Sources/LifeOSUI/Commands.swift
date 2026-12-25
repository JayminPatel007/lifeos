import LifeOSDomain

/// A key that works with ⌘, written as a menu item takes it: a capital letter is one with ⇧.
public struct Shortcut: Hashable, Sendable {
    public let key: String
}

/// Something the app can do from any screen. The menus and the palette have it from one table,
/// `AppStore.commands(in:)`, so that a shortcut cannot differ between them.
public struct PaletteCommand: Identifiable {
    public enum ID: Hashable, Sendable {
        case focus, alignment, cycles, knowledge
        case newAction
        case search, theme, zoomIn, zoomOut, actualSize
    }
    public let id: ID
    let title: String
    /// What its menu item says, when that is something else.
    var itemTitle: String?
    public var shortcut: Shortcut?
    /// Whether it has something to act on.
    public var applies = true
    /// It leaves the open screen and its forms as they are.
    var keepsScreen = false
    let run: @MainActor () -> Void

    public var menuTitle: String { itemTitle ?? title }
}

extension AppStore {
    /// Every command there is now, in the order of the palette. `window` is the one that zooms.
    private func commands(in window: ZoomWindow?) -> [PaletteCommand] {
        [
            PaletteCommand(id: .focus, title: "Go to Focus Zone", itemTitle: "Focus Zone", shortcut: .init(key: "1")) { self.open(.focus) },
            PaletteCommand(id: .alignment, title: "Go to Alignment Zone", itemTitle: "Alignment Zone", shortcut: .init(key: "2")) {
                self.open(.alignment)
            },
            PaletteCommand(id: .cycles, title: "Go to Cycles", itemTitle: "Cycles", shortcut: .init(key: "3")) { self.open(.cycles) },
            PaletteCommand(id: .knowledge, title: "Go to Knowledge", itemTitle: "Knowledge", shortcut: .init(key: "4")) {
                self.open(.knowledge)
            },
            PaletteCommand(id: .newAction, title: "New Action", shortcut: .init(key: "n")) { self.planAction() },
            PaletteCommand(id: .search, title: "Search", shortcut: .init(key: "f")) { self.startSearch() },
            PaletteCommand(
                id: .theme, title: "Switch to \(theme.isDark ? "light" : "dark")", itemTitle: "Switch Light and Dark",
                shortcut: .init(key: "L"), keepsScreen: true
            ) { self.switchTheme() },
            PaletteCommand(
                id: .zoomIn, title: "Zoom in", itemTitle: "Zoom In", shortcut: .init(key: "+"),
                applies: window?.canZoomIn == true, keepsScreen: true
            ) { window?.zoomIn() },
            PaletteCommand(
                id: .zoomOut, title: "Zoom out", itemTitle: "Zoom Out", shortcut: .init(key: "-"),
                applies: window?.canZoomOut == true, keepsScreen: true
            ) { window?.zoomOut() },
            PaletteCommand(
                id: .actualSize, title: "Actual size", itemTitle: "Actual Size", shortcut: .init(key: "0"),
                applies: window?.canZoomOut == true, keepsScreen: true
            ) { window?.showActualSize() },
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
    }
}
