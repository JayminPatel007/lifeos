# Plan: a command palette

Press ⇧⌘P in the Mac app, type a few letters, and press Return to run a command. ⇧⌘P is the shortcut of the Command Palette in VS Code on a Mac. The palette runs what the app can already do, so the server, the contract, and the database do not change.

Nothing here is built yet. When it is, [`design.md`](design.md) takes over the rules, and this plan moves to `docs/archive/`.

## How it works for you

| You do | What happens |
| --- | --- |
| ⇧⌘P, from any screen | The palette opens at the top center, with the cursor in its field. **Command Palette…** in the View menu does the same |
| Type nothing | The commands show under headings. Those for the selected Action come first, under its title. No row is highlighted, so Return does nothing yet |
| Type | The best matches show in one list, with the first highlighted. The last row is **Search for "dentist"**, with what you typed |
| Up, Down | Moves the highlight |
| Return, or a click | Closes the palette and runs the command |
| Escape, ⇧⌘P again, or a click outside | Closes the palette. The keyboard and the cursor go back to where they were |

- **Shortcuts.** A command that has a shortcut shows it at the right of its row.
- **Commands that do not apply.** The palette leaves out a command that has nothing to act on, such as **Complete** with no Action selected.
- **Server away.** A command that saves shows in `text_2` with "Server unreachable" and does not run.
- **Open forms.** A form with something typed asks "Discard what you typed?" first, as it does for the other ⌘ shortcuts. An open menu closes and saves its text. **End of day** and the weekly review stay open under the palette.

## The commands

There are 46, and one more for each active Life Aspiration. The last column is the PR that adds the command.

### Reflect and review

| Command | Also found by | PR |
| --- | --- | --- |
| Open End of day | reflect, journal, trackers, log | 1 |
| Open the weekly review | notes | 1 |
| Open the annual review | yearly | 1 |

### Go to

| Command | Also found by | PR |
| --- | --- | --- |
| Go to today | day | 1 |
| Go to Week, DuoCycle, Year, Trackers | priorities, habits | 1 |
| Go to Overview, Guiding Principles | pillars, purpose, upkeep | 1 |
| Go to Topics, NeuroBits, People, Remembrance | media, notes, documents, contacts, notables | 1 |
| Go to Focus Zone ⌘1, Alignment Zone ⌘2, Cycles ⌘3, Knowledge ⌘4 | | 1 |
| Go to *Health that lasts*, one for each active Life Aspiration | life aspiration | 1 |
| Open the last DuoCycle, once one is over | review | 1 |
| Go to a date… | day, calendar | 3 |

### New

| Command | Also found by | PR |
| --- | --- | --- |
| New Action ⌘N | add, task, todo | 1 |
| New Routine, DuoCycle, Topic, NeuroBit, person | add, habit, plan, note, media, contact | 1 |
| New Goal…, which asks for its Life Aspiration | add | 3 |
| New Project…, which asks for its Goal | add | 3 |
| Log an interaction…, which asks for the Person | person, people | 3 |

Each opens the screen that has its button today, and then the form. So what you made is in front of you when the form closes.

### App

| Command | Also found by | PR |
| --- | --- | --- |
| Search ⌘F | find | 1 |
| Switch to light, or Switch to dark ⇧⌘L | theme, mode, appearance | 1 |
| Zoom in ⌘+, Zoom out ⌘−, Actual size ⌘0 | larger, smaller, reset | 1 |
| Turn reminders on, or off | notifications | 1 |

### The selected Action

| Command | Also found by | For several | PR |
| --- | --- | --- | --- |
| Complete, or Reopen (Space) | done, finish | Complete only | 2 |
| Star, or Remove the star | success | No | 2 |
| Open the menu (Return) | edit, rename, note | No | 2 |
| Move to today, to tomorrow, to Monday 1 Feb | reschedule, postpone, next week | Yes | 2 |
| Mark waiting, or Stop waiting | blocked | No | 2 |
| Drop (Delete) | delete, remove, cancel | Yes | 2 |
| Move to a date… | reschedule, postpone | Yes | 3 |
| Set priority… | urgent | No | 3 |
| Move all in the Backlog…, with no selection needed | overdue, reschedule | Yes | 3 |

These follow the rules of Day. On a past day, only **Complete** and **Reopen** show. ⌘Z takes each one back.

### Left out on purpose

| Not a command | Why |
| --- | --- |
| ⌘P to open a record by name | ⌘F already finds every record from any screen, and Return opens the first. ⌘P stays free |
| Undo | ⌘Z is shorter. With the palette open, it would be unclear whether it takes back typing or a change |
| Drop a Goal, a Project, or a Routine, and remove a DuoCycle | They take other things along. Their own screen shows what |
| Edit a Goal, a Project, a Topic, or a Person | You need to find the record first. Search opens it, and **Edit** is there |
| Log a Tracker value | **Open End of day** has all of them in one place |
| Recently used commands first | VS Code has this. Use the palette for some weeks first. Two or three letters may be enough |

## Decisions

**Match whole words from their start, and then initials.** Every typed word has to start a word of the title or of "Also found by". If nothing matches, initials do, so "na" finds New Action. Case and accents do not matter. A throwaway script ran 38 queries on 48 commands: the 46, and two Life Aspirations.

| Matcher | Wanted command first |
| --- | ---: |
| Words, and then initials | 38 of 38 |
| Loose letters in order, close to what VS Code does | 27 of 38 |

The loose matcher looked at titles only. The author wrote the queries, the words, and the order together, so this shows that the rule can work. It does not measure real use.

**A command that changes an Action ranks below every other match.** With the commands in another order, "today" put **Move to today** above **Go to today**. Return would have moved an Action. For the same reason, no row is highlighted before you type.

**The keyboard goes back with its cursor.** In a test window, closing the palette left no field with the keyboard. Giving it back to a text field selected all of its text, so the next key would erase it. Restoring the selected range as well fixed this. A text area kept its cursor. The test waited for the palette to be gone first, so doing both at once is unproven. PR 1 checks it in the app.

**One table of commands.** Today `AppStore.Command` has seven cases, and `main.swift` has their titles and keys. The menus and the palette will read one table, so a shortcut cannot differ between them.

```swift
/// In LifeOSUI/Commands.swift
struct PaletteCommand: Identifiable {
	enum Effect {
		case run(@MainActor (AppStore, ZoomWindow?) -> Void)
		/// PR 3. Asks for one more thing, in the same field.
		case ask(Question)
	}
	let id: ID, group: Group, title: String, alsoFoundBy: [String]
	let shortcut: Shortcut?
	/// Off while the server is away.
	let saves: Bool
	let effect: Effect
}

/// In AppStore. `nil` is closed, so no second flag can disagree with it.
var palette: Palette?
struct Palette { var text = "", highlighted: PaletteCommand.ID?, step = Step.commands }
```

`store.paletteCommands` builds the list from what is open and selected. The matcher is a pure function in `LifeOSDomain`, and its tests need no window.

**Look.** It is 560 wide and starts 60 from the top. Rows are 36 high, and ten show before it scrolls. It uses the fill, edge, and radius of a menu (`design.md`, section 8), with no scrim. That is about 470 high, so it fits the smallest window of 960 × 600.

## Order

PR 1, then PR 2, then PR 3. Each starts from `main` after the one before it has merged, because all three edit `Commands.swift` and `AppStore.swift`. Each changes how the app is used, so each waits for the owner's review before it merges.

## PR 1. The palette, and the commands that need no selection

**Depends on:** nothing.

**Files**

- New in `mac/Sources`: `LifeOSDomain/CommandMatch.swift`, `LifeOSUI/Commands.swift`, `LifeOSUI/CommandPalette.swift`, `AppScenario/Palette.swift`
- Changed in `mac/Sources`: `LifeOSUI/{AppStore,Keyboard,RootView,ScreenTour}.swift`, `LifeOS/main.swift`, `AppScenario/main.swift`
- New tests: `LifeOSDomainTests/CommandMatchTests.swift`, `LifeOSUITests/PaletteTests.swift`
- `scripts/mac-e2e.sh`, `mac/README.md`, `README.md`, `CHANGELOG.md`, `docs/design.md` (sections 8, 10, and 12)

**Build**

- [ ] First commit: move the titles and keys of the Go menu and the theme item into the table. The menus look and work as before.
- [ ] Add the matcher and its order.
- [ ] Add `palette` to `AppStore`. `closeEverything()` and `closeTopmost()` close it, and `isScreenCovered` counts it.
- [ ] Make `canUndo` false while the palette is open, as with a dialog. Otherwise ⌘Z changes something behind it.
- [ ] Handle Up, Down, Return, and Escape for the palette at the top of `AppStore.handle(_:)`. Let the keys through while an input method is composing text.
- [ ] Remember who had the keyboard, and the selected range. Restore both on closing, before the command runs. If that field is gone, use `returnToList()`.
- [ ] Add the view and the PR 1 commands.

**You see:** ⇧⌘P, "week", Return opens Week.

**Verify**

- [ ] Unit: the 38 queries as a table, the order of ties, what shows while the server is away, and that each menu item and its command have the same key.
- [ ] Live: a new scenario, `scripts/mac-e2e.sh palette`, passes with these steps.
  - [ ] ⇧⌘P opens the palette from all four zones, and "week" with Return opens Week.
  - [ ] Type "Buy" in New Action, press ⇧⌘P and Escape, and type " milk". The field holds "Buy milk".
  - [ ] Do the same in the text of **End of day**.
  - [ ] Press ⇧⌘P and Return with an Action selected. Nothing changes on the server.
  - [ ] Press ⇧⌘P in a form with something typed. The form asks, and the text is still there.
  - [ ] "dentist" and **Search for "dentist"** show the Action in Search.
  - [ ] Screenshots in dark, in light, and at the largest zoom in the smallest window. Nothing is cut off.
- [ ] Live: the `keyboard`, `typing`, and `zoom` scenarios still pass.
- [ ] VoiceOver says the highlighted command when it changes.
- [ ] Perf: measure `main` first. Time "Command palette" in `ScreenTour`, from asking for it until it is drawn. `main` has no such figure, so the limit is fixed: it fails above 50 ms. Search took 24 ms in 1.6.0. It also fails if `scripts/perf.sh compare` says that launch, Day, or memory got worse.

## PR 2. Commands for the selected Actions

**Depends on:** PR 1.

**Files:** `Commands.swift`, `CommandPalette.swift`, `AppStore.swift`, `PaletteTests.swift`, `AppScenario/Palette.swift`, `CHANGELOG.md`, `docs/design.md`.

**Build**

- [ ] Add the commands of PR 2 from the table. They call `toggleDone`, `toggleStar`, `move`, `apply`, `changeTogether`, and `openMenuOfSelection`, which exist.
- [ ] Show the title of the Action, or "3 selected", at the right of each row, so that you know what will change.
- [ ] Keep `hasMenu` and `canPlanSelected` as the only rules for what applies.

**You see:** select an Action, ⇧⌘P, "tom", Return moves it to tomorrow, and "Moved to tomorrow" shows with **Undo ⌘Z**.

**Verify**

- [ ] Unit: which commands show for an open, done, dropped, and expected Action, for several, on a past day, and with nothing selected. "today" puts **Go to today** first.
- [ ] Live: in the `palette` scenario, complete, move, star, and drop an Action. The server stores each one, and ⌘Z brings each one back.
- [ ] Live: move three selected Actions at once, and take it back with one ⌘Z.
- [ ] Live: the `editing` and `past-days` scenarios still pass.
- [ ] Perf: the same figure and the same 50 ms limit, on the day with 200 more Actions.

## PR 3. Commands that ask for one more thing

**Depends on:** PR 2.

**Files:** the files of PR 2, and `KnowledgeScreens.swift` for the cursor in a new interaction.

**Build**

- [ ] Add `Question`: a list to choose from, or a date to type. The field empties, and its prompt says what is asked, such as "Which Goal?".
- [ ] Make Escape go back to the commands, and close the palette the second time.
- [ ] Read dates with what the app has: `Day.toOpen(written:today:)` for **Go to a date…**, and `Day(written:today:)` for moving. Show how the text was read before Return.
- [ ] Add the commands of PR 3 from the tables.

**You see:** ⇧⌘P, "new proj", Return, "10K", Return opens New Project for that Goal.

**Verify**

- [ ] Unit: each question, a date that cannot be read, and a question with nothing to choose from.
- [ ] Live: in the `palette` scenario, make a Project, move an Action to "Friday", go to "18 July", and log an interaction, all without the mouse. The server stores each one.
- [ ] Live: Escape from a question changes nothing.
- [ ] Perf: the list of Goals in the `crowded` life opens in 50 ms.

## Not proven yet

- Restoring the keyboard in the app itself. The test was a small window with SwiftUI fields.
- That these are the words you would type. Write down the ones that miss, and add them to "Also found by".
