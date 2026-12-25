# Plan: a command palette, zen mode, and extensions

Press ⇧⌘P in the Mac app, type a few letters, and press Return to run a command. ⇧⌘P is the shortcut of the Command Palette in VS Code on a Mac. The palette runs what the app can already do, so the server, the contract, and the database do not change.

Two more things come with it. **Zen mode** hides what is around your work. **Extensions** are parts of the app that you can switch on and off. The first one, **Shortcut hints**, shows the shortcut when you do something without it.

All five PRs are built. [`design.md`](../design.md) has the rules now. Two boxes below are still open, because they need a person: hearing VoiceOver, and clicking an item of the View menu.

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

There are 48, and one more for each active Life Aspiration. The last column is the PR that adds the command.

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
| Go to a date… | day, calendar | 5 |

### New

| Command | Also found by | PR |
| --- | --- | --- |
| New Action ⌘N | add, task, todo | 1 |
| New Routine, DuoCycle, Topic, NeuroBit, person | add, habit, plan, note, media, contact | 1 |
| New Goal…, which asks for its Life Aspiration | add | 5 |
| New Project…, which asks for its Goal | add | 5 |
| Log an interaction…, which asks for the Person | person, people | 5 |

Each opens the screen that has its button today, and then the form. So what you made is in front of you when the form closes.

### App

| Command | Also found by | PR |
| --- | --- | --- |
| Search ⌘F | find | 1 |
| Switch to light, or Switch to dark ⇧⌘L | theme, mode, appearance | 1 |
| Zoom in ⌘+, Zoom out ⌘−, Actual size ⌘0 | larger, smaller, reset | 1 |
| Turn reminders on, or off | notifications | 1 |
| Turn zen mode on, or off | focus, distraction, quiet | 2 |
| Extensions… | plugins, shortcut hints, settings | 3 |

### The selected Action

| Command | Also found by | For several | PR |
| --- | --- | --- | --- |
| Complete, or Reopen (Space) | done, finish | Complete only | 4 |
| Star, or Remove the star | success | No | 4 |
| Open the menu (Return) | edit, rename, note | No | 4 |
| Move to today, to tomorrow, to Monday 1 Feb | reschedule, postpone, next week | Yes | 4 |
| Mark waiting, or Stop waiting | blocked | No | 4 |
| Drop (Delete) | delete, remove, cancel | Yes | 4 |
| Move to a date… | reschedule, postpone | Yes | 5 |
| Set priority… | urgent | No | 5 |
| Move all in the Backlog…, with no selection needed | overdue, reschedule | Yes | 5 |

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

## Zen mode

Run **Turn zen mode on** from the palette, or choose **Zen Mode** in the View menu.

| Screen | What goes away |
| --- | --- |
| Every screen | The navigation bar and the time strip |
| Day, as well | The Goal cards, the curves, and the footer with the Trackers and the reflection. The list moves to the middle, 650 wide |

- **What stays.** Day keeps its date, New Action, and every section of the list, so that no overdue Action is hidden without a word. **Undo**, the bar for several Actions, and "Server unreachable" still show.
- **Getting around.** The palette and every shortcut work. **Open End of day** still opens its panel.
- **Leaving.** Escape leaves it, once nothing else is open or selected. So does **Turn zen mode off**.
- **Not remembered.** The app always starts without it, so it never opens with its navigation missing.
- **No full screen.** VS Code goes full screen too. Here the green button of the window does that, and zen mode leaves the window alone.
- **No shortcut.** VS Code uses ⌘K and then Z. LifeOS has no shortcuts of two steps, and "zen" in the palette is short.

## Extensions

**Extensions…** in the palette, and in the app menu, opens a form with one row for each: its name, one sentence, and a switch. A switch works at once, and LifeOS remembers it.

**They come with LifeOS.** You cannot install one from somebody else. Loading other people's code would need a stable interface, a way to limit what it reads, and care for both in every release. LifeOS holds private texts, so that is a decision of its own. For your own scripts, there are `lifeos` and Raycast.

**What makes one.** It adds to the app, the app is whole without it, and it keeps no data of its own. A list in the code has them all, so a second one is one more entry and its own view.

### Shortcut hints

After you do something with the mouse that has a shortcut, a line at the top center says so for four seconds. An example is "Next time: ⌘4 opens Knowledge". It takes no clicks and no keyboard, and it is clear of **Undo**.

| You click | The hint |
| --- | --- |
| Focus Zone, Alignment Zone, Cycles, or Knowledge | ⌘1 to ⌘4 |
| Into New Action | ⌘N |
| Into the search field | ⌘F |
| The checkbox of an Action in Day | Space, for the selected Action |
| ⋯ on a row | Return, for the selected Action |
| **Drop** in the menu of an Action | Delete, for the selected Action |
| **Move to…**, **Complete**, or **Drop** with several selected | Return, Space, or Delete |
| An item of the Go or View menu that has a shortcut | That shortcut |
| A palette command that has a shortcut | That shortcut, also when you ran it with Return |

- **On at first.** Someone who needs the hints does not know to look for them.
- **Not too often.** The same shortcut shows at most once in ten minutes. Otherwise, ticking off ten Actions shows the same line ten times.
- **Only for the same thing.** **Add an Action** on a Project has no hint, because ⌘N does not choose the Project. **Undo ⌘Z** has none either, because the button already says it.
- **Not for VoiceOver.** A press that comes from VoiceOver shows no hint.

## Decisions

**Match whole words from their start, and then initials.** Every typed word has to start a word of the title or of "Also found by". If nothing matches, initials do, so "na" finds New Action. Case and accents do not matter. A throwaway script ran 41 queries on 50 commands: the 48, and two Life Aspirations.

| Matcher | Wanted command first |
| --- | ---: |
| Words, and then initials | 41 of 41 |
| Loose letters in order, close to what VS Code does | 28 of 41 |

The loose matcher looked at titles only. The author wrote the queries, the words, and the order together, so this shows that the rule can work. It does not measure real use.

**A command that changes an Action ranks below every other match.** With the commands in another order, "today" put **Move to today** above **Go to today**. Return would have moved an Action. For the same reason, no row is highlighted before you type.

**The keyboard goes back with its cursor.** In a test window, closing the palette left no field with the keyboard. Giving it back to a text field selected all of its text, so the next key would erase it. Restoring the selected range as well fixed this. A text area kept its cursor. The test waited for the palette to be gone first, so doing both at once is unproven. PR 1 checks it in the app.

**One table of commands.** Today `AppStore.Command` has seven cases, and `main.swift` has their titles and keys. The menus and the palette will read one table, so a shortcut cannot differ between them.

```swift
/// In LifeOSUI/Commands.swift
struct PaletteCommand: Identifiable {
	enum Effect {
		case run(@MainActor (AppStore, ZoomWindow?) -> Void)
		/// PR 5. Asks for one more thing, in the same field.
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

**A button says for itself what it teaches.** In a test window, the action of a clicked button saw `NSApp.currentEvent` as a mouse event. A menu shortcut and a key in the event monitor both came as a key event. After an `await`, the click was still the current event. So the button asks during its own action, and `AppStore` does not guess later. The test did not cover a click on a menu item, or a press from VoiceOver. A press from VoiceOver may still find an old click there, so the button also checks how old the event is. PR 3 checks both.

**Look.** It is 560 wide and starts 60 from the top. Rows are 36 high, and ten show before it scrolls. It uses the fill, edge, and radius of a menu (`design.md`, section 8), with no scrim. That is about 470 high, so it fits the smallest window of 960 × 600.

## Order

PR 1, PR 2, PR 3, PR 4, PR 5. Zen mode and the extensions need only the palette, so they come before the commands for Actions. Each PR starts from `main` after the one before it has merged, because all of them edit `Commands.swift` and `AppStore.swift`. Each changes how the app is used, so each waits for the owner's review before it merges.

## PR 1. The palette, and the commands that need no selection

**Depends on:** nothing.

**Files**

- New in `mac/Sources`: `LifeOSDomain/CommandMatch.swift`, `LifeOSUI/Commands.swift`, `LifeOSUI/CommandPalette.swift`, `AppScenario/Palette.swift`
- Changed in `mac/Sources`: `LifeOSUI/{AppStore,Keyboard,RootView,ScreenTour}.swift`, `LifeOS/main.swift`, `AppScenario/main.swift`
- New tests: `LifeOSDomainTests/CommandMatchTests.swift`, `LifeOSUITests/PaletteTests.swift`
- `scripts/mac-e2e.sh`, `mac/README.md`, `README.md`, `CHANGELOG.md`, `docs/design.md` (sections 8, 10, and 12)

**Build**

- [x] First commit: move the titles and keys of the Go menu and the theme item into the table. The menus look and work as before.
- [x] Add the matcher and its order.
- [x] Add `palette` to `AppStore`. `closeEverything()` and `closeTopmost()` close it, and `isScreenCovered` counts it.
- [x] Make `canUndo` false while the palette is open, as with a dialog. Otherwise ⌘Z changes something behind it.
- [x] Handle Up, Down, Return, and Escape for the palette at the top of `AppStore.handle(_:)`. Let the keys through while an input method is composing text.
- [x] Remember who had the keyboard, and the selected range. Restore both on closing, before the command runs. If that field is gone, use `returnToList()`.
- [x] Add the view and the PR 1 commands.

**You see:** ⇧⌘P, "week", Return opens Week.

**Verify**

- [x] Unit: the queries for the PR 1 commands as a table, the order of ties, what shows while the server is away, and that each menu item and its command have the same key.
- [x] Live: a new scenario, `scripts/mac-e2e.sh palette`, passes with these steps.
  - [x] ⇧⌘P opens the palette from all four zones, and "week" with Return opens Week.
  - [x] Type "Buy" in New Action, press ⇧⌘P and Escape, and type " milk". The field holds "Buy milk".
  - [x] Do the same in the text of **End of day**.
  - [x] Press ⇧⌘P and Return with an Action selected. Nothing changes on the server.
  - [x] Press ⇧⌘P in a form with something typed. The form asks, and the text is still there.
  - [x] "dentist" and **Search for "dentist"** show the Action in Search.
  - [x] Screenshots in dark, in light, and at the largest zoom in the smallest window. Nothing is cut off.
- [x] Live: the `keyboard`, `typing`, and `zoom` scenarios still pass.
- [ ] VoiceOver says the highlighted command when it changes.
- [x] Perf: measure `main` first. Time "Command palette" in `ScreenTour`, from asking for it until it is drawn. `main` has no such figure, so the limit is fixed: it fails above 50 ms. Search took 24 ms in 1.6.0. It also fails if `scripts/perf.sh compare` says that launch, Day, or memory got worse. Measured on 2026-12-25 against 1.6.0: the palette took 19 ms, launch and Day stayed within 4%, and memory went from 238 to 250 MB, which is under the 15% that counts as worse.

## PR 2. Zen mode

**Depends on:** PR 1.

**Files:** `Commands.swift`, `AppStore.swift`, `RootView.swift`, `DayScreen.swift`, `DayLayout.swift`, `LifeOS/main.swift`, `LifeOSUITests/ZenTests.swift`, `AppScenario/Palette.swift`, `README.md`, `CHANGELOG.md`, `docs/design.md`.

**Build**

- [x] Add `isZen` to `AppStore`, and the command. Make it the last thing that Escape closes, after it leaves a text field, so that it does not end while you type.
- [x] Leave out the navigation bar and the time strip in `RootView`.
- [x] Leave out the cards, the curves, and the footer in Day, and center the list.
- [x] Save the reflection and a typed Tracker number when the footer goes away, as on every other way out.

**You see:** ⇧⌘P, "zen", Return, and only the day's list is left. Escape brings everything back.

**Verify**

- [x] Unit: Escape closes a menu, then the selection, then zen mode. A new launch starts without it.
- [x] Live: in a scenario of its own, `zen`, type a reflection and turn zen mode on. The server stores the text.
- [x] Live: in zen mode, add an Action, complete it, take it back with ⌘Z, open Week with the palette, and come back to Day.
- [x] Live: screenshots of Day and Week in dark, in light, and in the smallest window. The owner looks at these before the merge, because nobody has drawn this yet.
- [x] Perf: measure Day on `main` first. In zen mode, Day may take no longer than Day does there, because it draws less. Measured on 2026-12-25: 64 ms in zen mode, against 90 ms for Day in 1.6.0 and 93 ms with this change.

## PR 3. Extensions, and Shortcut hints

**Depends on:** PR 2, for the order only.

**Files**

- New in `mac/Sources/LifeOSUI`: `Extensions.swift`, `ShortcutHints.swift`
- Changed: `AppStore.swift`, `Commands.swift`, `Dialogs.swift`, `RootView.swift`, `DayScreen.swift`, `Panels.swift`, `KnowledgeScreens.swift`, `LifeOS/main.swift`, `AppDriving/AppDriver.swift`
- New tests: `LifeOSUITests/ExtensionTests.swift`, `AppScenario/Extensions.swift`
- `scripts/mac-e2e.sh`, `mac/README.md`, `README.md`, `CHANGELOG.md`, `GLOSSARY.md`, `docs/design.md`

**Build**

- [x] Add `enum Extension: String, CaseIterable` with its name, its sentence, and whether it is on at first.
- [x] Give `AppStore` the ones that are on, and a closure that saves them, as it has for the theme.
- [x] Add `--extensions` to the app, so that a scenario names its own and your choice stays. The other scenarios run with none.
- [x] Add the **Extensions** form.
- [x] Add `store.didByHand(_:)`. Each button in the table calls it in its own action, with its command. It does nothing if a key did it, if the last click is older than a second, if the extension is off, or if the hint showed in the last ten minutes.
- [x] Take the shortcut from the table of commands, so that a hint cannot name a wrong key. Space, Return, and Delete join that table.
- [x] Add a real mouse click to `AppDriver`. Its `press` goes through Accessibility, which is no click.

**You see:** click **Knowledge**, and "Next time: ⌘4 opens Knowledge" shows. Press ⌘4, and nothing shows.

**Verify**

- [x] Unit: each row of the hint table, no hint for a key, none within ten minutes and one after it, and none while the extension is off.
- [x] Live: a new scenario, `scripts/mac-e2e.sh extensions`, passes with these steps.
  - [x] Click a zone, a field, a checkbox, ⋯, and **Drop**. Each shows its hint.
  - [ ] Click an item of the View menu. No scenario can: an app in the background has no menu bar. Try it by hand.
  - [x] Do the same with the keys. No hint shows.
  - [x] Press a zone through Accessibility, as VoiceOver does. No hint shows.
  - [x] Turn **Shortcut hints** off and click again. No hint shows, also after a restart.
  - [x] Drop an Action with the mouse. The hint and **Undo ⌘Z** both show, and neither covers the other.
- [x] Perf: measure `main` first. `scripts/perf.sh compare` says that no screen got worse with the extension on. Measured on 2026-12-25 against 1.6.0: every screen stayed within 3%.

## PR 4. Commands for the selected Actions

**Depends on:** PR 3.

**Files:** `Commands.swift`, `CommandPalette.swift`, `AppStore.swift`, `PaletteTests.swift`, `AppScenario/Palette.swift`, `CHANGELOG.md`, `docs/design.md`.

**Build**

- [x] Add the commands of PR 4 from the table. They call `toggleDone`, `toggleStar`, `move`, `apply`, `changeTogether`, and `openMenuOfSelection`, which exist.
- [x] Show the title of the Action, or "3 selected", at the right of each row, so that you know what will change. Before anything is typed, the heading above them says it.
- [x] Keep `canPlan`, which `hasMenu` uses, and `canPlanSelected` as the only rules for what applies.

**You see:** select an Action, ⇧⌘P, "tom", Return moves it to tomorrow, and "Moved to tomorrow" shows with **Undo ⌘Z**.

**Verify**

- [x] Unit: which commands show for an open, done, dropped, and expected Action, for several, on a past day, and with nothing selected. "today" puts **Go to today** first.
- [x] Live: in a scenario of its own, `palette-actions`, complete, move, star, and drop an Action. The server stores each one, and ⌘Z brings each one back.
- [x] Live: move three selected Actions at once, and take it back with one ⌘Z.
- [x] Live: the `editing` and `past-days` scenarios still pass.
- [x] Perf: the same figure and the same 50 ms limit, on the day with 200 more Actions. 29 and 31 ms on 2026-12-25, with an Action selected.

## PR 5. Commands that ask for one more thing

**Depends on:** PR 4.

**Files:** the files of PR 4, and `KnowledgeScreens.swift` for the cursor in a new interaction.

**Build**

- [x] Add `Question`: a list to choose from, or a date to type. The field empties, and its prompt says what is asked, such as "Which Goal?".
- [x] Make Escape go back to the commands, and close the palette the second time.
- [x] Read dates with what the app has: `Day.toOpen(written:today:)` for **Go to a date…**, and `Day(written:today:)` for moving. Show how the text was read before Return.
- [x] Add the commands of PR 5 from the tables.

**You see:** ⇧⌘P, "new proj", Return, "10K", Return opens New Project for that Goal.

**Verify**

- [x] Unit: each question, a date that cannot be read, and a question with nothing to choose from.
- [x] Live: in a scenario of its own, `palette-questions`, make a Project, move an Action to "Friday", go to "18 July", and log an interaction, all without the mouse. The server stores each one.
- [x] Live: Escape from a question changes nothing.
- [x] Perf: the list of Goals opens in 50 ms. 17 ms on 2026-12-25, in the long life that `scripts/perf.sh` uses, not the `crowded` one.

## Not proven yet

- Restoring the keyboard in the app itself. The test was a small window with SwiftUI fields.
- That ten minutes is the right pause between two hints.
- That these are the words you would type. Write down the ones that miss, and add them to "Also found by".
