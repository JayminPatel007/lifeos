# LifeOS for Mac

The LifeOS app. It has every screen of [`docs/design.md`](../docs/design.md).

| Target | Holds |
| --- | --- |
| `LifeOSDomain` | The rules, with no UI and no network |
| `LifeOSServer` | The gRPC client. `lifeos` links to `proto/lifeos`, and the build generates the messages from it |
| `LifeOSUI` | The screens, colors and fonts |
| `LifeOS` | The app |
| `ServerSupervision` | The rules that keep an installed server running, and that say when a backup is due, which ones the menu lists, and which ones the second folder lacks |
| `ServerMenu` | The menu bar icon that runs the server of an installed app, and backs up, copies, and restores its data. It also does that for `lifeos backup`. See [`docs/releasing.md`](../docs/releasing.md) |
| `AppDriving` | Drives the app through macOS Accessibility, and fills a server with the sample life |
| `AppScenario` | The end-to-end scenarios |
| `AppSession` | Uses a running app one step at a time, for `scripts/user-test.sh`. `AppSession menu <pid> [item]` reads the menu of a menu bar icon, or presses an item in it |

It needs macOS 15 and the Command Line Tools. Xcode is optional: `@State` ships only with Xcode, so the views do without it. With the server running, from the repository root:

```sh
swift run --package-path mac LifeOS
```

The first build takes a few minutes, because it compiles gRPC and `protoc`. Add `--server ip:port` for a server on another address, and `--theme light` for the light theme. Without it, the app opens in the theme you used last. `--zoom 150` opens it at 150%, from 100 to 200, and leaves the size you chose yourself as it is. `--extensions none` turns every extension off, and with a file in place of `none`, that file keeps which ones are on. Your own choice stays as it is. This build gives no reminders. `--reminders file.txt` offers them and writes them to that file. It has no backups either, because it has no menu bar program. `--backups file.sock` names the socket of a program that answers for one. That program is the one to ask before a restore, and the app never does.

```sh
swift test --package-path mac    # the rules, and the contrast of the colors
scripts/mac-e2e.sh               # the app against the real server, with screenshots in artifacts/e2e/mac
```

The scenarios run eight at a time, each with its own database, server, and app. Name one to run it alone, as in `scripts/mac-e2e.sh changes`.

| Scenario | Checks |
| --- | --- |
| `dark`, `light` | Every screen, with the sample life of the design |
| `changes` | Saving on every screen, a change made in another window, and losing the server |
| `editing` | Correcting and dropping an Action, changing a Tracker value, dropping a Project and a Goal, putting a Life Aspiration away from its page and from each list of what to fix, and taking back each change with ⌘Z |
| `details` | What an Action holds beside its plan, such as its note, its Person, its deadline, its reminder, and that it waits: in its menu, on its row, and after a move and ⌘Z |
| `past-days` | Coming back after a day and after three weeks: changing several Actions at once, moving the Backlog and what **End of day** says is still open, starring what was left open, correcting a past day, and going to one by its date |
| `goals` | How a Goal is going: its Tracker and what was last done, whole in a window of the size it opens at, its Routines’ days, and one order of Goals on every screen |
| `planning` | Planning ahead and reviewing: from a Goal to its first Action, the stars of a coming day, the review beside next week, and from each count to what it counts |
| `typing` | Leaving typed text in every way, from another screen to quitting, and that none is lost, nor on the way from the footer of Day into **End of day** and back. That “Not saved yet” shows when a save failed or has to wait, and not before. Also what the app says about a wrong or unlikely value, and when it stops. When the app becomes active, it shows what another client added, and the text stays |
| `keyboard` | The cursor in the field where typing is expected, Tab in reading order, and moving an Action without the mouse |
| `knowledge` | Interactions, NeuroBits and the Actions they are for, and finding what is half remembered |
| `crowded` | More of everything than the design draws, and that all of it can still be reached |
| `zoom` | The keys that change the size, and that nothing is cut off at the largest size in the smallest window, on every screen and in its menus and forms |
| `palette` | The command palette: it opens from every zone and over **End of day**, runs commands, asks before it leaves a form, and gives the keyboard back with its cursor. It also says how fast the palette opens |
| `palette-actions` | The commands of the palette for one selected Action and for several, and taking back each with ⌘Z. Also going to a Goal and an Action by their names, and then their commands |
| `palette-questions` | The commands of the palette that ask for a date, a Goal, a Person, a priority, or a Project, all from the keyboard |
| `backups` | The two commands of the palette for backups, against a made-up service: making one, also without the server, a failure, choosing one of 366, and a service that hangs. Also that the app saves what is typed and quits when the menu bar program tells it to |
| `zen` | Zen mode: what it hides, that the reflection is saved when its field goes, a day lived in it, and the way out |
| `extensions` | Shortcut hints: after a click of the mouse, and not after a key or a press by VoiceOver. Also switching them off, and that they stay off after a restart |
| `first-use` | Empty screens, and building a life from nothing |

`speed` is not among them: [`scripts/perf.sh`](../docs/performance/README.md) runs it to time the app.

They need Accessibility permission for your terminal, in System Settings > Privacy & Security, and an unlocked screen.

## Simulated users

In Claude Code, `/user-test 3` sends three agents to use the app as different people would, those who have waited longest since their last run, and files GitHub issues for the bugs and usability problems they run into. Features come back as a shortlist of at most 10 for you to pick from, and [`docs/ideas.md`](../docs/ideas.md) remembers the ones you decline. After a fix, `/user-test recheck <issue>` sends the same person back to see whether it helped. Words after the number give them something to look at: `/user-test 4 weekly review`. Names send certain people: `/user-test planner returner`. `/user-test all` sends everyone, five at a time. Three groups send people for a purpose: `everyday` for rough edges, `ideas` for what is missing, and `method` for whether LifeOS helps over months. Up to five can run at once. Each has its own database, server, and app in the background. The screen must stay unlocked.

The skill is in [`.claude/skills/user-test`](../.claude/skills/user-test/SKILL.md), with a file for each person in `personas/`. The newcomer and the low-vision user were set aside while LifeOS has one user. Bring them back before it is open source: `git checkout 854156a -- .claude/skills/user-test/personas/1-newcomer.md .claude/skills/user-test/personas/9-low-vision-user.md`. `scripts/user-test.sh help` lists what an agent can do in the app, and every step and screenshot stays in `artifacts/user-test/`.

If Xcode is installed but its license is not accepted, `swift` and `git` refuse to run. Accept it with `sudo xcodebuild -license`, or use the Command Line Tools with `export DEVELOPER_DIR=/Library/Developer/CommandLineTools`.

Archivo is under the SIL Open Font License and Phosphor under the MIT license. The names of the emoji in `emoji.txt` come from [gemoji](https://github.com/github/gemoji) 4.1.0, under the MIT license.
