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
        case goToDate, newGoal, newProject, newInteraction
        case newAction, newRoutine, newDuoCycle, newTopic, newNeuroBit, newPerson
        case search, theme, zen, zoomIn, zoomOut, actualSize, reminders, extensions, backUp, restoreBackup
        /// For the selected Actions.
        case complete, star, openMenu, moveTo(Day), moveToDate, move, prioritize, setProject, wait, drop
        case moveStillOpen, moveBacklog
        /// For the selected Goal.
        case changeGoal(Goal.Status)
        /// Goes to a Goal or an Action.
        case open(SearchResult.Hit.Item)
        /// Looks for what is typed in the palette.
        case searchFor
        /// Answers the question that the palette asks, such as with the day or the ID of a Goal.
        case answer(String)
    }
    /// The headings of the palette.
    enum Group: String, CaseIterable { case selection = "Selected", endOfDay = "End of day", backlog = "Backlog", reflect = "Reflect and review", goTo = "Go to", new = "New", app = "App" }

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
    /// What it changes, such as the title of the selected Action, or what an answer belongs to.
    var subject = ""
    /// At the right of its row when it has no shortcut, such as "3 planned".
    var note = ""
    enum Effect {
        case run(@MainActor () -> Void)
        /// Asks for one more thing, in the same field.
        case ask(Question)
    }
    let effect: Effect

    public var menuTitle: String { itemTitle ?? title }
    /// How far down it comes among what is typed, whatever fits best. What changes Actions at once, without a form, is below
    /// what only opens something. What replaces everything in LifeOS is at the end.
    var caution: Int { id == .restoreBackup ? 2 : [.selection, .endOfDay, .backlog].contains(group) ? 1 : 0 }
}

extension PaletteCommand {
    init(
        id: ID, group: Group, title: String, itemTitle: String? = nil, alsoFoundBy: [String] = [], shortcut: Shortcut? = nil,
        applies: Bool = true, isListed: Bool = true, isOn: Bool = false, saves: Bool = false, keepsScreen: Bool = false,
        subject: String = "", note: String = "", run: @escaping @MainActor () -> Void
    ) {
        self.init(
            id: id, group: group, title: title, itemTitle: itemTitle, alsoFoundBy: alsoFoundBy, shortcut: shortcut, applies: applies,
            isListed: isListed, isOn: isOn, saves: saves, keepsScreen: keepsScreen, subject: subject, note: note, effect: .run(run))
    }
}

/// One more thing that a command has to know. Each answer is a row, and does what the command is for.
struct Question {
    /// Stands in the empty field, such as "Which Goal?".
    let prompt: String
    enum Answers {
        /// All of them show, and typing leaves the ones that fit.
        case choose(@MainActor () -> [PaletteCommand])
        /// The days that the typed text can mean, the likely one first.
        case date(@MainActor (String) throws(Day.Unreadable) -> [PaletteCommand])
        /// As `choose`, of what someone else has to be asked for first. That starts with the question, and not with the palette.
        case lookUp(@MainActor () async throws(BackupRefusal) -> [PaletteCommand])
    }
    let answers: Answers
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
        forTheSelection + forTheGoal + [forTheEndOfDay, forTheBacklog] + reviews + places + makers + forTheApp(in: window) + [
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
            PaletteCommand(
                id: .goToDate, group: .goTo, title: "Go to a date…", alsoFoundBy: ["day", "calendar"],
                effect: .ask(Question(prompt: "Which date? Such as 18 July or last Friday", answers: .date { text throws(Day.Unreadable) in
                    let days = try Day.toOpen(written: text, today: self.today)
                    return days.map { day in
                        // Two that differ by the year both say it.
                        self.answer(day.iso, day.long(today: days.first { $0.year != day.year } ?? self.today)) { self.goTo(day) }
                    }
                }))),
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
        /// The answers are made again for every row that shows, so that a Goal that is gone goes away.
        func asker(
            _ id: PaletteCommand.ID, _ title: String, _ alsoFoundBy: [String], _ prompt: String,
            _ answers: @escaping @autoclosure @MainActor () -> [PaletteCommand]
        ) -> PaletteCommand {
            PaletteCommand(
                id: id, group: .new, title: title, alsoFoundBy: alsoFoundBy, applies: !answers().isEmpty, saves: true,
                effect: .ask(Question(prompt: prompt, answers: .choose(answers))))
        }
        var alignment: Alignment? { life?.alignment }
        var aspirations: [LifeAspiration] { alignment?.aspirations.filter(\.isActive) ?? [] }
        return [
            PaletteCommand(
                id: .newAction, group: .new, title: "New Action", alsoFoundBy: ["add", "task", "todo"], shortcut: .init(key: "n", does: "starts a new Action"), saves: true
            ) { self.planAction() },
            asker(.newGoal, "New Goal…", ["add"], "Which Life Aspiration?", aspirations.map { aspiration in
                answer(aspiration.id.text, aspiration.title) {
                    self.go(.aspiration(aspiration.id))
                    self.dialog = .goal(aspiration, editing: nil)
                }
            }),
            asker(.newProject, "New Project…", ["add"], "Which Goal?", (alignment?.goalsToChoose() ?? []).map { goal in
                answer(goal.id.text, goal.title, subject: alignment?.aspiration(goal.aspiration)?.title ?? "") {
                    self.go(.aspiration(goal.aspiration))
                    self.dialog = .project(goal, editing: nil)
                }
            }),
            maker(.newRoutine, "Routine", ["habit"], on: .overview, .routine(nil, editing: nil)),
            maker(.newDuoCycle, "DuoCycle", ["plan"], on: .duoCycle, .duoCycle(editing: nil)),
            maker(.newTopic, "Topic", [], on: .topics, .topic(editing: nil, title: "")),
            maker(.newNeuroBit, "NeuroBit", ["note", "media", "book", "article", "podcast", "course", "video"], on: .neuroBits, .neuroBit(editing: nil, topics: [], title: "")),
            maker(.newPerson, "person", ["contact"], on: .people, .person(editing: nil, name: "")),
            asker(.newInteraction, "Log an interaction…", ["person", "people", "talk", "call", "met"], "With whom?", (self.life?.people ?? []).map { person in
                answer(person.id.text, person.name) { self.logInteraction(with: person.id) }
            }),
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
                alsoFoundBy: ["focus", "distraction", "quiet", "hide"], isOn: isZen, keepsScreen: true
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
        ] + forTheBackups
    }

    /// The server has no part in these, so they work while it is away.
    private var forTheBackups: [PaletteCommand] {
        guard let backups, backups.isThere else { return [] }
        return [
            PaletteCommand(id: .backUp, group: .app, title: "Back up now", alsoFoundBy: ["save", "copy", "export"], keepsScreen: true) {
                Task { await self.backUp() }
            },
            PaletteCommand(
                id: .restoreBackup, group: .app, title: "Restore a backup…", alsoFoundBy: ["go back", "recover"], keepsScreen: true,
                effect: .ask(Question(prompt: "Which backup?", answers: .lookUp { () async throws(BackupRefusal) in
                    try await backups.backups().map { backup in
                        self.answer(
                            backup.id, backup.title(today: self.today), alsoFoundBy: backup.alsoFoundBy(today: self.today), note: backup.reason
                        ) { Task { await self.restore(backup) } }
                    }
                }))),
        ]
    }

    /// These follow the rules of Day: a past day can only be corrected, and what a Routine will bring can only be read.
    private var forTheSelection: [PaletteCommand] {
        let several = severalSelected, action = several.isEmpty ? plan?.actions.first { $0.id == selection } : nil
        let subject = action?.title.text ?? "\(several.count) selected", done = min(day, today)
        let isOver = action.map { $0.isDropped || $0.isDone(by: done) } == true
        /// Can be changed, and is still to do.
        let isOpen = action.map { canPlan($0) && $0.isOpen } == true
        func canChange(_ change: SharedChange) -> Bool { life?.split(several.map(\.id), by: change).go.isEmpty == false }
        func command(
            _ id: PaletteCommand.ID, _ title: String, _ alsoFoundBy: [String], _ key: (name: String, does: String)? = nil,
            applies: Bool, isListed: Bool = true, note: String = "", run: @escaping @MainActor () async -> Void
        ) -> PaletteCommand {
            PaletteCommand(
                id: id, group: .selection, title: title, alsoFoundBy: alsoFoundBy,
                shortcut: key.map { Shortcut(key: $0.name, does: $0.does, hasCommand: false) }, applies: applies, isListed: isListed,
                saves: true, subject: subject, note: note
            ) { Task { await run() } }
        }
        func move(to day: Day, _ name: String, _ alsoFoundBy: [String] = []) -> PaletteCommand {
            command(
                .moveTo(day), "Move to \(name)", ["reschedule", "postpone"] + alsoFoundBy,
                applies: isOpen && action?.doDate != day || canPlanSelected && canChange(.move(to: day)), note: planned(on: day) ?? ""
            ) {
                if let action { await self.move(action, to: day) } else { await self.changeTogether(several.map(\.id), .move(to: day)) }
            }
        }
        /// What the Action menu lists, without what it has now.
        func projects() -> [PaletteCommand] {
            guard let action, let life else { return [] }
            let current: RecordID<Project>?
            switch action.link {
            case .routine: return []
            case .project(let id): current = id
            case .none: current = nil
            }
            func link(to project: RecordID<Project>?, _ title: String, of goal: String = "") -> PaletteCommand {
                answer(project?.text ?? "none", title, subject: goal, saves: true) { Task { await self.apply(.link(project), to: action.id) } }
            }
            return (current == nil ? [] : [link(to: nil, "No project")])
                + life.alignment.projectGroups().flatMap { group in
                    group.projects.filter { $0.id != current }.map { link(to: $0.id, $0.title, of: group.goal.title) }
                }
        }
        let star = action.flatMap { snapshot?.star(of: $0) }, isStarred = star == .free(isOn: true)
        let canStar = if case .comesToday = star { true } else { isStarred || star == .free(isOn: false) }
        let isWaiting = action?.isWaiting == true, monday = today.monday.adding(7), tomorrow = today.adding(1)
        return [
            command(
                .complete, action?.isDropped == true ? "Restore" : isOver ? "Reopen" : "Complete", isOver ? ["undo"] : ["done", "finish"],
                ("Space", "completes the selected Action"),
                applies: action.map { !$0.isExpected } ?? canChange(.complete(on: done))
            ) { if let action { await self.toggleDone(action) } else { await self.completeSelected() } },
            command(.star, isStarred ? "Remove the star" : "Star", ["success"], applies: canStar) {
                if let action { await self.toggleStar(action) }
            },
            command(
                .openMenu, "Open the menu", ["edit", "rename", "note"], ("Return", "opens the menu of the selected Action"),
                applies: action.map(canPlan) == true
            ) { _ = self.openMenuOfSelection() },
            move(to: today, "today"), move(to: tomorrow, "tomorrow"),
        ] + (monday == tomorrow ? [] : [move(to: monday, monday.long(today: today), ["next week"])]) + [
            PaletteCommand(
                id: .moveToDate, group: .selection, title: "Move to a date…", alsoFoundBy: ["reschedule", "postpone"],
                applies: isOpen || canPlanSelected && canChange(.drop(on: today)), saves: true, subject: subject,
                effect: .ask(dateToMove(subject) { day in
                    if let action { await self.move(action, to: day) } else { await self.changeTogether(several.map(\.id), .move(to: day)) }
                })),
            command(
                .move, "Move to…", [], ("Return", "moves the selected Actions"), applies: !several.isEmpty && canPlanSelected, isListed: false
            ) { self.askToMoveSelected() },
            PaletteCommand(
                id: .prioritize, group: .selection, title: "Set priority…", alsoFoundBy: ["urgent"], applies: isOpen, saves: true,
                subject: subject,
                effect: .ask(Question(prompt: "Which priority?", answers: .choose {
                    Priority.allCases.filter { $0 != action?.priority }.map { priority in
                        self.answer(priority.name, priority.name, subject: subject, saves: true) {
                            if let action { Task { await self.apply(.prioritize(priority), to: action.id) } }
                        }
                    }
                }))),
            PaletteCommand(
                id: .setProject, group: .selection, title: "Set project…", alsoFoundBy: ["goal", "link"],
                applies: isOpen && !projects().isEmpty, saves: true, subject: subject,
                effect: .ask(Question(prompt: "Which Project?", answers: .choose(projects)))),
            command(.wait, isWaiting ? "Stop waiting" : "Mark waiting", ["blocked"], applies: isOpen) {
                if let action { await self.apply(.wait(since: isWaiting ? nil : self.today), to: action.id) }
            },
            command(
                .drop, "Drop", ["delete", "remove", "cancel"], ("Delete", "drops the selected Action"),
                applies: isOpen || canPlanSelected && canChange(.drop(on: today))
            ) { if let action { await self.apply(.drop(on: self.today), to: action.id) } else { await self.dropSelected() } },
        ]
    }

    /// What its buttons say on the page of its Life Aspiration. A Goal that nobody chose there has none.
    private var forTheGoal: [PaletteCommand] {
        guard case .aspiration = place, case .goal(let id) = node, let goal = life?.alignment.goal(id) else { return [] }
        return goal.changes.map { change in
            let alsoFoundBy =
                switch change.status {
                case .completed: ["done", "finish"]
                case .dropped: ["delete", "remove", "cancel"]
                case .active, .notStarted: ["start", "reopen"]
                }
            return PaletteCommand(
                id: .changeGoal(change.status), group: .selection, title: change.verb, alsoFoundBy: alsoFoundBy, saves: true, subject: goal.title
            ) { Task { await self.change(goal, by: change) } }
        }
    }
    /// The Goals and the open Actions with this title. Each row only goes there.
    private func records(titled typed: String) -> [PaletteCommand] {
        guard let life else { return [] }
        return life.goalsAndOpenActions(titled: typed).map { hit in
            let (subject, note) =
                switch hit.item {
                case .goal(_, let aspiration, let status): (life.alignment.aspiration(aspiration)?.title ?? "", "Goal, \(status.name.lowercased())")
                case .action(let action): ("", action.name(today: today))
                default: ("", "")
                }
            return PaletteCommand(id: .open(hit.item), group: .goTo, title: hit.title, subject: subject, note: note) { self.open(hit) }
        }
    }

    /// What the open End of day panel says is still open.
    private var forTheEndOfDay: PaletteCommand {
        let open = isEndOfDayOpen ? snapshot.map { $0.life.stillOpen(after: $0.day) } ?? [] : []
        return moveAll(.moveStillOpen, .endOfDay, "Move all still open…", [], open, "still open")
    }
    private var forTheBacklog: PaletteCommand {
        let overdue = if case .day = place { plan?.sections.first { $0.kind == .backlog }?.actions ?? [] } else { [Action]() }
        return moveAll(.moveBacklog, .backlog, "Move all in the Backlog…", ["overdue"], overdue, "overdue")
    }
    /// One moves as several do, so that it can be taken back over the End of day panel too.
    private func moveAll(
        _ id: PaletteCommand.ID, _ group: PaletteCommand.Group, _ title: String, _ alsoFoundBy: [String], _ actions: [Action], _ state: String
    ) -> PaletteCommand {
        let subject = "\(actions.count) \(state)"
        return PaletteCommand(
            id: id, group: group, title: title, alsoFoundBy: ["reschedule"] + alsoFoundBy, applies: !actions.isEmpty, saves: true,
            subject: subject, effect: .ask(dateToMove(subject) { await self.changeTogether(actions.map(\.id), .move(to: $0)) }))
    }

    private func answer(
        _ id: String, _ title: String, alsoFoundBy: [String] = [], subject: String = "", note: String = "", saves: Bool = false,
        run: @escaping @MainActor () -> Void
    ) -> PaletteCommand {
        PaletteCommand(id: .answer(id), group: .app, title: title, alsoFoundBy: alsoFoundBy, saves: saves, subject: subject, note: note, run: run)
    }
    /// Asks for the day to move something to.
    private func dateToMove(_ subject: String, move: @escaping @MainActor (Day) async -> Void) -> Question {
        Question(prompt: "Which date? Such as Friday or 1 May", answers: .date { text throws(Day.Unreadable) in
            let day = try Day(written: text, today: self.today)
            return [
                self.answer(day.iso, day.long(today: self.today), subject: subject, note: self.planned(on: day) ?? "", saves: true) {
                    Task { await move(day) }
                }
            ]
        })
    }

    /// `nil` when what it is about has gone.
    public func command(_ id: PaletteCommand.ID, in window: ZoomWindow?) -> PaletteCommand? {
        commands(in: window).first { $0.id == id }
    }

    /// Does what a menu item says, unless a form has to be answered first.
    public func perform(_ id: PaletteCommand.ID, in window: ZoomWindow?) {
        guard let command = command(id, in: window), command.keepsScreen || mayLeaveForm(),
            case .run(let run) = command.effect
        else { return }
        run()
        didByHand(id)
    }

    // MARK: The palette

    /// What the open palette lists: every command, or the ones that fit what is typed, best first, and then the records that do.
    /// After a question, its answers.
    var paletteCommands: [PaletteCommand] {
        guard let palette else { return [] }
        if let question = palette.question {
            func fitting(_ answers: [PaletteCommand]) -> [PaletteCommand] {
                palette.isTyped ? CommandMatch.find(palette.text, in: answers, title: \.title, alsoFoundBy: { [$0.subject] + $0.alsoFoundBy }) : answers
            }
            switch question.answers {
            case .choose(let answers): return fitting(answers())
            case .date(let read): return palette.isTyped ? (try? read(palette.text)) ?? [] : []
            case .lookUp: return fitting((try? palette.lookedUp?.get()) ?? [])
            }
        }
        let all = commands(in: paletteKeyboard?.window).filter { $0.applies && $0.isListed }
        guard palette.isTyped else { return all }
        let found = CommandMatch.find(palette.text, in: all, title: \.title, alsoFoundBy: \.alsoFoundBy)
        // So that Return on "today" opens it, and moves nothing.
        return (0...2).flatMap { caution in found.filter { $0.caution == caution } } + records(titled: palette.text) + [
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
        guard !commands.isEmpty else { return }
        let index = highlighted(in: commands).flatMap { now in commands.firstIndex { $0.id == now.id } }
        palette?.highlighted = commands[index.map { min(max($0 + step, 0), commands.count - 1) } ?? (step > 0 ? 0 : commands.count - 1)].id
    }
    /// Says that nothing fits. Half a date is not a mistake until Return.
    var paletteProblem: String? {
        guard let palette, let question = palette.question else { return nil }
        let nothingFound = palette.isTyped && paletteCommands.isEmpty ? "Nothing found" : nil
        switch question.answers {
        case .choose: return nothingFound
        case .lookUp:
            switch palette.lookedUp {
            case nil: return nil
            case .failure(let refusal): return refusal.reason
            case .success(let answers): return answers.isEmpty ? "No backups yet" : nothingFound
            }
        case .date(let read):
            guard palette.isTyped, palette.isSubmitted else { return nil }
            do throws(Day.Unreadable) {
                _ = try read(palette.text)
                return nil
            } catch { return error.reason }
        }
    }
    func submitPalette() { if let highlighted { run(highlighted) } else { palette?.isSubmitted = true } }
    /// Escape: from a question back to the commands, and from there out.
    func leavePalette() { if palette?.question != nil { palette = Palette() } else { closePalette() } }
    func canRun(_ command: PaletteCommand) -> Bool { !command.saves || !isUnreachable }
    /// Closes the palette first, so that a command that asks for the keyboard gets it last.
    func run(_ command: PaletteCommand) {
        guard canRun(command) else { return }
        switch command.effect {
        case .ask(let question):
            let asking = Palette(question: question)
            palette = asking
            if case .lookUp(let lookUp) = question.answers {
                Task {
                    let result: Result<[PaletteCommand], BackupRefusal>
                    do throws(BackupRefusal) { result = .success(try await lookUp()) } catch { result = .failure(error) }
                    // The palette can be closed by now, or ask something else.
                    if palette?.id == asking.id { palette?.lookedUp = result }
                }
            }
        case .run(let run):
            closePalette()
            run()
        }
        // Also after Return, because its own keys are fewer.
        teach(command.id)
    }
}
