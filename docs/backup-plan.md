# Plan: back up LifeOS, and restore a backup

LifeOS backs itself up once a day, and whenever you choose **Back Up Now** in its menu bar icon. **Restore** in the same menu brings a backup back. Before it does, it backs up what you have now, so you can always change your mind. The `lifeos` command, Raycast, and the command palette can do both too.

All seven PRs are built. One check of PR 7 is open, because it needs a person in Raycast. The server and the database schema do not change. The gRPC contract gets one new service, which the menu bar program answers.

## What you have today

- Before PR 2, only `scripts/deploy.sh` backed up the prod database, before each install. What you entered between two releases had no backup.
- Restoring works only as part of an install, from a terminal in this repository: `scripts/deploy.sh 1.6.0 <backup>`.
- The backups are on the same disk as the database. On 2026-12-26 this Mac had no Time Machine disk set up (`tmutil destinationinfo`). If the disk fails, the data and every backup go together. PR 4 is for that.

## How it works for you

The menu of the menu bar icon gets a new part:

| Item | What it does |
| --- | --- |
| Last backup: today, 09:12 | Says how old the newest backup is. After a failure it says why, such as "Backup failed: Docker is not running" |
| **Back Up Now** | Makes a backup while you keep working |
| **Restore** | Opens a list of the ten newest backups, such as "Fri 26 Dec, 09:12, daily", and **Choose a File…** for any other |
| **Show Backups** | Opens the folder in Finder |
| **Also Copy Backups To…** (PR 4) | Keeps a second copy in a folder you choose, such as one in iCloud Drive or on another disk |

The same from other places:

| Where | Back up | Restore |
| --- | --- | --- |
| Command line (PR 5) | `lifeos backup create --prod` | `lifeos backup list --prod`, and then `lifeos backup restore <id> --prod`, or `--file <path>` |
| Command palette, ⇧⌘P (PR 6) | **Back up now** | **Restore a backup…**, which lists the backups in the same field |
| Raycast (PR 7) | **Back Up Now** | **Restore Backup**, a list of the backups |

**Every day.** The first time in a day that the server is healthy, the menu bar program makes a backup. If the Mac was off for a week, it makes one backup, not seven. If a backup fails, it tries again an hour later.

**Restoring.** You choose a backup in any of these places. The menu bar program then always asks the same question on your screen:

> **Go back to Fri 26 Dec, 09:12?**
> What you entered since then leaves LifeOS. A backup of how it is now is made first, so you can come back to it.
> **Cancel** / **Restore**

**Cancel** is the default button. After **Restore**:

1. The app closes, if it is open. It saves what you typed first. If it asks about text it cannot save and you choose **Go back**, the restore stops and nothing changes.
2. The server stops. `lifeos` and Raycast say that LifeOS does not answer.
3. LifeOS backs up the current data as `before-restore`.
4. It loads the chosen backup beside your data, checks it, and brings it up to the current version.
5. It swaps the two, starts the server, and opens the app again if it was open.

If anything fails before the swap, your data is as it was. The server starts again, and a message says what went wrong.

`lifeos backup restore` waits for your answer and for the restore. Then it prints which backup LifeOS is back to, and the id of the `before-restore` one.

## What a backup holds

- **In it:** everything in the database. That is all you enter in LifeOS, private texts included.
- **Not in it:** the settings of the app on this Mac, which are the theme, the zoom, the extensions, and whether reminders are on. The change that `lifeos undo` keeps is not in it either.
- **Format:** one file from `pg_dump -Fc`, as `deploy.sh` makes now. The backups you already have can be restored too, `before-reset.dump` among them.
- **Names:** `20261226-091200-daily.dump`, and also `-manual`, `-before-restore`, and `-before-1.7.0`.
- **Who can read it:** only your user account. The files are not encrypted by themselves. FileVault is on, so the disk is.

## Your call

Each has a default, so none of them holds up PR 1.

| Question | Default in this plan |
| --- | --- |
| Should backups also go off this Mac, such as to iCloud Drive? They hold your reflections and notes, not encrypted by LifeOS | Yes, but off until you choose a folder |
| When are old backups deleted? | Never. A backup is about 57 KB now, so a year of daily ones is about 21 MB. Look again when one passes 1 MB |
| Is once a day often enough? | Yes. You can lose at most what you entered since the last daily one. **Back Up Now** covers a risky moment |

## Decisions

**The menu bar program does it.** It is the only part of LifeOS that is always running, reaches Docker, and can stop the server.

| Other place | Why not |
| --- | --- |
| The gRPC server | It would have to replace the database under itself. `pg_dump` is not on this Mac, only in the Postgres container, and the server does not know about Docker |
| `lifeos` by itself | It would need Docker, and the menu bar program would start the server again in the middle of a restore. It asks the menu bar program instead |
| The LifeOS app by itself | It is closed most of the day, and a restore has to close it. It asks the menu bar program too |
| An export to JSON | A second format of every table, to keep in step with each migration. It is worth its own plan if you want to read the data elsewhere |

**The others ask it over gRPC.** The command line and the app already speak gRPC, and Raycast runs `lifeos`. So the menu bar program answers one new service. The server cannot answer it, because it is stopped during a restore.

```proto
// proto/lifeos/v1/backup.proto
service BackupService {
	rpc ListBackups(ListBackupsRequest) returns (ListBackupsResponse);
	rpc CreateBackup(CreateBackupRequest) returns (CreateBackupResponse);
	// Asks the user on screen, and answers when the restore is over.
	rpc RestoreBackup(RestoreBackupRequest) returns (RestoreBackupResponse);
}
message Backup {
	string id = 1;       // such as 20261226-091200-daily
	string made_at = 2;  // RFC 3339
	string reason = 3;
	int64 bytes = 4;
}
message RestoreBackupRequest {
	oneof source {
		string id = 1;
		string path = 2;
	}
}
message RestoreBackupResponse {
	bool cancelled = 1;
	Backup before_restore = 2;
}
```

**It listens on a socket file, not on a port.** The file is `~/Library/Application Support/LifeOS/sockets/127.0.0.1-50151.sock`, named after the server it belongs to, as the undo files are. Every installation has its file in this one folder, so it is not the one with the backups of prod. Only your user account can open it. So `--prod` never reaches the Rehearsal, and development has no such file. There, `lifeos backup` says that only an installed LifeOS has backups. [ADR 3](adr/0003-the-menu-bar-program-answers-backup-calls.md) has the reasons.

**Only you can say yes to a restore.** AI agents use `lifeos` too, and one of them should not replace your data by mistake. So no flag skips the question, and the callers do not ask a second one. An agent that can control your screen could still click it. Without a screen, such as over SSH, use `scripts/deploy.sh <version> <backup>`.

**One script saves and restores.** `deploy.sh` has both already. They move to `scripts/backup.sh`, `bundle.sh` puts it in the app beside `compose.yaml`, and `deploy.sh` and the menu bar program both run it. So a fix to the restore reaches both.

```sh
# LIFEOS_COMPOSE_PROJECT, LIFEOS_COMPOSE_FILE, and LIFEOS_DB_PORT say which LifeOS.
backup.sh save <folder> <reason>         # prints the path of the new backup
backup.sh restore <file> <server binary> # the server has to be stopped
```

It exits with 0 when it is done, 1 when it failed, and 2 when it was called wrongly, such as without one of the three settings. A restore that fails has changed nothing. The last line of a failure, on stderr, starts with `error: ` and says what to do, so the menu can show it.

**The restore gets safer than it is now.** A throwaway Postgres container, with the servers of 1.0.0 and 1.6.0, showed this:

| Question | Observed | So the plan |
| --- | --- | --- |
| Can the swap happen in one step? | Yes. Two `ALTER DATABASE … RENAME` in one transaction commit or roll back together | Does this. Today `deploy.sh` drops the old database and then renames the new one, so a crash in between leaves no database named `lifeos` |
| What if the file is a dump of something else? | It loads, the migrations run on it, and LifeOS is **empty** with no error | Refuses a file whose database has no `_sqlx_migrations` table, before it migrates |
| What if the backup is from an older LifeOS? | `lifeos-server migrate` takes it from version 15 to 37 | Migrates beside the live data, before the swap |
| What if it is from a newer LifeOS? | `migrate` fails: "migration 16 was previously applied but is missing" | Stops there, and says "This backup is from a newer LifeOS. Update LifeOS first" |
| What if the file is cut short? | Reading all of it fails at 60, 90, and 99%. `pg_restore --list` misses the one at 99% | Reads each new backup in full before giving it its final name |
| What if something is still connected? | The rename waits 5 seconds and fails | Ends the other connections first |
| What if the restore is killed while it loads? | The live data is untouched, and the next run can remove what was left | Starts each run by dropping `lifeos_restored` and `lifeos_replaced` |
| Can a backup run while the server does? | Yes | Does not stop the server for a backup |
| Does `lifeos undo` do harm after a restore? | It can. It adds a removed DuoCycle that was made after the backup | Deletes the undo file of that server after a restore from the menu bar program. See PR 3 |

**How long it takes.** Measured in that container on this Mac:

| Data | Save | Load |
| --- | ---: | ---: |
| An empty LifeOS, 60 KB | 0.10 s | 0.12 s |
| 100,000 Actions with notes, 5.6 MB | 0.51 s | 0.51 s |

PR 3 measured a whole restore in LifeOS Rehearsal: 2.65 s until the server is healthy, of which **Restart Server** alone takes 0.9 s.

**What is due comes from the folder.** No setting remembers when the last backup ran. The program looks at the names of the files, so a crash, a restart, or a new release cannot confuse it. The rule is a pure function in `ServerSupervision`, tested without files or a clock:

```swift
public struct Backup: Equatable, Sendable {
	public enum Reason: Equatable, Sendable { case daily, manual, beforeRestore, beforeRelease(String) }
	public let file: URL, madeAt: Date, reason: Reason
	/// nil for a file that LifeOS did not name. Choose a File… still takes it.
	public init?(file: URL, calendar: Calendar)
}

public struct BackupSchedule: Sendable {
	/// Why the last try failed. nil when it did not.
	public private(set) var problem: String?
	/// True when today has no daily backup, and nothing was tried in the last hour.
	public func isDue(now: Date, backups: [Backup], calendar: Calendar) -> Bool
	public mutating func made(at: Date)
	public mutating func failed(_ reason: String, at: Date)
	/// True when backups fail, and the newest one is more than 3 days old.
	public func needsAttention(now: Date, backups: [Backup]) -> Bool
}
```

There are no entities, aggregates, or repositories, because a backup is a file that never changes.

**Watching stops during a restore.** The program looks at the server every two seconds and starts it when it is gone. During a restore that would start it in the middle. `Host` is an actor, but it can take other calls while it waits for a command. So a restore first ends the watching and waits for the last look, as **Restart Server** does, and starts it again at the end.

## Left out on purpose

- **Settings for backups outside the menu bar icon.** The folder for the second copy is chosen there only.
- **A `--yes` flag for `lifeos backup restore`.** See **Only you can say yes to a restore**.
- **Bringing back one Goal or one Action.** A restore is all or nothing.
- **Backups of the development database.** It holds test data.
- **Encrypted backups.** They need a password, and losing it loses the backups. Choose an encrypted disk if you want this.

## Order

| PR | What | Needs |
| --- | --- | --- |
| 1 | One script that saves and restores safely | nothing |
| 2 | Backups every day, and **Back Up Now** | PR 1 |
| 3 | Restore from the menu | PR 2 |
| 4 | A second copy somewhere else | PR 2 |
| 5 | `lifeos backup` | PR 3 |
| 6 | The command palette | PR 5 |
| 7 | Raycast | PR 5 |

They land in this order. PR 3, PR 4, and PR 5 all edit `ServerMenu/main.swift`, so each starts from `main` after the one before it has merged. PR 6 and PR 7 share only `README.md` and `CHANGELOG.md`, so they can be built at the same time.

PR 2 to PR 7 change how LifeOS is used, so each waits for the owner's review before it merges.

No test touches prod. They use a compose project of their own, or LifeOS Rehearsal.

## PR 1. One script that saves and restores safely

**Depends on:** nothing.

**Files**

- New: `scripts/backup.sh`, `scripts/backup-test.sh`
- Changed: `scripts/deploy.sh`, `docs/releasing.md`, `README.md` (the list of scripts), `CHANGELOG.md`

**Build**

- [x] First commit: move `pg_dump` and `restore()` out of `deploy.sh` into `backup.sh`, with no change in what they do.
- [x] `save` writes to `<name>.part`, readable only by you. It reads the file back in full with `pg_restore -f /dev/null`, renames it, and prints its path. It never overwrites a file.
- [x] `restore` does this in order, and stops at the first failure:
  1. Drop `lifeos_restored` and `lifeos_replaced`, if they are there.
  2. Load the file into `lifeos_restored`.
  3. Refuse it without a `_sqlx_migrations` table.
  4. Run `<server binary> migrate` on it.
  5. End the other connections to both databases.
  6. Rename both in one transaction.
  7. Drop `lifeos_replaced`.
- [x] Each failure ends with one line that starts with `error: ` and says what to do.
- [x] `deploy.sh` passes the server of the release that it installs. When it puts the old app back, it passes the old server.

**You see:** nothing new in LifeOS. `scripts/deploy.sh <version> <backup>` refuses a wrong file, where today it leaves you an empty LifeOS.

**Verify**

- [x] Unit: `scripts/backup-test.sh` starts its own Postgres on a free port, with compose project `lifeos-backup-test-<pid>`, and removes it at the end. It passes with these cases.
  - [x] Fill it through `lifeos`, save, change things, restore. `pg_dump --data-only` before and after is the same.
  - [x] A file cut to 60%, a file cut to 99%, a text file, a dump of another database, and a backup from a newer LifeOS are each refused. The live data is the same as before each one.
  - [x] A backup from version 15 of the database restores and is at the newest version.
  - [x] Kill the restore after each step from 1 to 6. A database named `lifeos` is there each time, with all of the old data or all of the new. Then the same restore runs again and works.
  - [x] It works with another `psql` connected.
  - [x] Drop a Goal, restore, and run `lifeos undo`. Do the same with a removed DuoCycle. The restored data stays the same.
- [x] Live: `scripts/release.sh --rehearse`, add an Action, and rehearse again. The backup is there. `LIFEOS_INSTANCE=rehearsal scripts/deploy.sh <version> <backup>` brings back the state before. The same command with a dump of another database fails, and the Rehearsal app runs again with its data.
- [x] Perf: the time of `save` and `restore` with 100,000 Actions, five runs each, against the same steps from `deploy.sh` on `main`, measured first. It fails above 2 s for `save` or 3 s for `restore`.

**What turned out differently**

- After a restore, `lifeos undo` of a dropped Goal refuses. For a removed DuoCycle it says "Took back `lifeos duo-cycle remove`", but the DuoCycle is there already and the server leaves it as the backup has it. If you made that DuoCycle after the backup, undo adds it to the restored data.
- A restore that is refused also drops `lifeos_restored`, so the contents of a wrong file do not stay in the database.
- If only the last step fails, the restore has worked. It then prints a warning and exits with 0. The next restore drops `lifeos_replaced`.
- When an install fails, `deploy.sh` says "is not installed" and no longer "did not start", because the reason can be the file.

**Measured** on 2026-12-26 with 100,000 Actions, a backup of 5.5 MB. These are medians of five runs on each side, in turns:

| Step | `main` | `backup.sh` | Slowest run | Limit |
| --- | ---: | ---: | ---: | ---: |
| `save` | 0.51 s | 0.71 s | 0.71 s | 2 s |
| `restore` | 0.97 s | 1.08 s | 1.52 s | 3 s |

`save` is slower because it reads the backup back, which takes 0.17 s. `restore` runs three more short commands in the container and `migrate`.

## PR 2. Backups every day, and Back Up Now

**Depends on:** PR 1.

**Files**

- New in `mac`: `Sources/ServerSupervision/Backups.swift`, `Sources/AppDriving/MenuBarIcon.swift`, `Tests/ServerSupervisionTests/BackupTests.swift`
- Changed in `mac/Sources`: `ServerMenu/{main,Host,Installation}.swift`, `ServerSupervision/Supervision.swift`, `AppSession/main.swift`
- `scripts/bundle.sh`, `docs/releasing.md`, `README.md`, `mac/README.md`, `CHANGELOG.md`

**Build**

- [x] First: find out whether `AppDriving` can press an item in the menu of a menu bar icon, through `AXExtrasMenuBar`. If it cannot, a person does the steps marked with "click" below, and the PR says so.
- [x] `bundle.sh` copies `backup.sh` into the menu bar app, before it is signed.
- [x] Add `Backup` and `BackupSchedule`.
- [x] After a healthy look, make the daily backup if it is due.
- [x] Make one backup at a time. While one runs, the item says "Backing up…" and is off.
- [x] Add the line for the last backup, **Back Up Now**, and **Show Backups**.
- [x] Show the warning triangle when a backup fails and the newest one is more than 3 days old.
- [x] Take "Backups are made only when you deploy" out of the limits in `releasing.md`.

**You see:** "Last backup: today, 09:12" in the menu, and a file each day in the folder.

**Verify**

- [x] Unit: the names, both ways, and names LifeOS did not write. Due with no backups, with one from yesterday, with one from today, with only a manual one from today, after a week off, across midnight, on the day the clocks change, and within an hour of a failure.
- [x] Live, in LifeOS Rehearsal:
  - [x] Start it with no daily backup. One appears within 10 seconds of the filled icon. Restart the server, and there is still one.
  - [x] Click **Back Up Now** while the app is open. A `-manual` file appears, and the app shows no "Server unreachable".
  - [x] Make the backups folder read-only, and click **Back Up Now**. The menu says why it failed. Make it writable, click again, and the line shows the new backup.
  - [x] Run `scripts/backup-test.sh` against the copy of `backup.sh` inside the built app.
- [x] Perf: `lifeos today` with 100,000 Actions, 50 runs without a backup and 50 while backups run one after another. The run without a backup on `main` is the baseline. It fails if the median grows by more than 50 ms.

**What turned out differently**

- `AppDriving` can press the items, so no step needs a person. `AXExtrasMenuBar` gives the whole menu, with the menus inside it, and the menu does not open on screen. macOS reports success for an item that is off and does nothing, so the new `MenuBarIcon` checks that first. `AppSession menu <pid> [item]` prints the menu, or presses an item.
- `Host` waited for commands with `Process.waitUntilExit()`, which can wait forever when two run at once. No two did until now. **Restart Server** during a backup then never started the server again. `Host` now waits for the signal that a command ended.
- The pause of an hour holds after a success too. So a folder that cannot be read, or a clock that jumps, does not lead to a backup every two seconds. It also holds after **Back Up Now**.
- `BackupSchedule` keeps the reason of a failure. A failure without any backup shows the triangle at once.
- A save that takes more than 10 minutes is ended and counts as failed. Without that, a Docker that does not answer would stop the backups, and the menu would say "Backing up…" for good.
- **Restart Server** does not stop a save. **Stop Server and Quit** waits up to 3 seconds for it, because launchd ends the program after 5, and then ends the script, which removes its `.part` file.
- `ServerMenu.Work` says what the program does with the data: `none` or `saving`. PR 3 adds `restoring` there.

**Measured** on 2026-12-26. `lifeos today` with 100,000 Actions and a backup of 5.4 MB, in turns of ten runs, and all of it twice:

| | Runs | Median | Slowest run |
| --- | ---: | ---: | ---: |
| `main`, without a backup, before the change and after it | 50 and 50 | 17.1 and 16.8 ms | 19.5 ms |
| Without a backup | 50 and 50 | 18.7 and 18.7 ms | 44.7 ms |
| While backups follow each other, 0.68 s each | 50 and 50 | 19.0 and 19.1 ms | 31.6 ms |

The median grows by 0.4 ms at most between turns, and by 2.3 ms against `main`. The limit is 50 ms. Each of the 100 runs overlapped a backup. The server program is the same on both sides, so the difference to `main` is the pause between the turns, which is inferred.

In LifeOS Rehearsal, the daily backup was there 1 second after the install said that the server ran. With a save slowed down to 6 s, a server that was killed was started again 2.7 s later, and **Restart Server** had it healthy after 3.0 s.

## PR 3. Restore from the menu

**Depends on:** PR 2.

**Files**

- New in `mac`: `Sources/ServerMenu/Restore.swift`
- Changed in `mac`: `Sources/ServerMenu/{main,Host,Installation}.swift`, `Sources/LifeOS/main.swift`, `Sources/ServerSupervision/Backups.swift`, `Tests/ServerSupervisionTests/BackupTests.swift`
- Changed: `scripts/{backup,backup-test}.sh`
- `docs/releasing.md`, `README.md`, `CHANGELOG.md`

**Build**

- [x] Add the **Restore** list, **Choose a File…**, and the question, with **Cancel** as the default.
- [x] Close the app the normal way, so that it saves, and wait until it is gone. Find it by its path, so a Rehearsal never closes prod. Stop the restore after 60 seconds if it is still open, and say so.
- [x] End the watching, stop the server, save as `before-restore`, and run `backup.sh restore`. If saving fails, do not restore.
- [x] Whatever happened, start the watching again. Open the app again if it was open.
- [x] While it runs, the menu says "Restoring…", and **Restart Server**, **Back Up Now**, and **Restore** are off.
- [x] Say at the end what happened: "LifeOS is back to Fri 26 Dec, 09:12", or the reason it is not.
- [x] Add "Move to another Mac" to `releasing.md`: install a release there, then **Choose a File…**.

**You see:** choose yesterday's backup, and LifeOS opens a few seconds later as it was yesterday. Choose the `before-restore` one, and it is as it was today.

**Verify**

- [x] Unit: the order and the words of the list, and which ten it has.
- [x] Live, in LifeOS Rehearsal:
  - [x] Add "A", back up, add "B", and restore. The app opens with "A" and without "B". Restore the `before-restore` backup, and both are there.
  - [x] Type half a reflection, and restore without leaving the field. The `before-restore` backup has that text.
  - [x] Choose a text file. LifeOS says what is wrong, and runs with its data.
  - [x] Choose **Go back** when the app asks about unsaved text. Nothing changes.
  - [x] Kill the menu bar program during the load. launchd starts it again, and the data is whole.
  - [x] Restore with the app closed. It stays closed.
  - [x] Prod's server answers during all of this, and it is the same process as before.
- [x] Perf: the time from **Restore** to a healthy server, with 100,000 Actions, five runs. **Restart Server** on `main` is the baseline, measured first. It fails above 10 s, or above the baseline plus 5 s.

**What turned out differently**

- After a restore, the menu bar program deletes the file that `lifeos undo` keeps for its server. So a DuoCycle that you removed after the backup cannot come back into the restored data. If the file cannot be deleted, the restore still counts as done.
- `ServerMenu.restore(_ file: URL)` is the one function for a restore. It asks the question and returns `back(before:)`, `cancelled`, or `failed`. The menu shows the result. PR 5 calls the same function. It finishes when the caller goes away, and it refuses to start while a backup or another restore runs.
- No answer for 5 minutes is **Cancel** already in this PR. The daily backup waits while the question is open, so a forgotten question would have stopped the backups.
- macOS does not tell who asked an app to quit that the user chose **Go back**. Asking the app with an Apple Event would, but needs a permission. So the app now posts a notification, `LifeOSStaysOpen`, and the restore stops at once. Without it, the restore would have waited out the 60 seconds, and gone on if you quit the app in that time.
- After a second, the restore brings the app to the front, because it most likely asks something.
- When the menu bar program was killed, `backup.sh` went on, and swapped the data 3 seconds after launchd had started the server again. Now it looks before the swap whether its caller is still there, and gives up if not.
- **Stop Server and Quit** and SIGTERM end a restore at once, and the data is as it was. During the swap, `backup.sh` ignores the request to stop, and Docker does not get it, because it runs in a process group of its own. So the swap ends, and the program knows it. The program ends itself after 4 seconds whatever happens, because launchd kills it after 5.
- **Restart Server** is part of the watching now. Before, two clicks left two loops watching the server, and one of them could have started it during a restore.
- A backup from another year has the year in its name in the list.

**Measured** on 2026-12-26 in LifeOS Rehearsal, with 100,000 Actions and a backup of 5.4 MB, from the click to a new server that is healthy:

| | Runs | Median | Slowest run |
| --- | ---: | ---: | ---: |
| **Restart Server** on `main` | 5 | 0.96 s | 1.04 s |
| **Restart Server** | 5 | 0.89 s | 0.90 s |
| **Restore** | 5 | 2.65 s | 2.70 s |

The limit is 5.96 s. With the app open, it showed Day again after 5.3 to 5.5 s, in three runs. About 2 s of that is the pause until the program looks at the new server.

These runs had a step slowed down to 1.5 or 3 s, so that the stop came in the middle of it. The server was healthy 0.8 to 0.9 s after each new start:

| Stopped by | While it saves or loads | In the swap |
| --- | --- | --- |
| **Stop Server and Quit**, SIGTERM, `launchctl bootout` | Gone after 0.05 to 0.13 s, the data as before | Gone after 1.6 to 1.8 s, at the end of the swap, with the restored data |
| SIGKILL while it loads | launchd started it again, the data as before | |

## PR 4. A second copy somewhere else

**Depends on:** PR 2. It lands after PR 3.

**Files**

- New in `mac`: `Sources/ServerMenu/Copying.swift`
- Changed in `mac`: `Sources/ServerMenu/{main,Host,Installation}.swift`, `Sources/ServerSupervision/Backups.swift`, `Tests/ServerSupervisionTests/BackupTests.swift`
- `docs/releasing.md`, `README.md`, `CHANGELOG.md`

**Build**

- [x] First, with a throwaway app: choose a folder in iCloud Drive, write to it, sign the app again as a new release would, and write again. macOS may ask for permission after every release, because the app is signed for this Mac only. If it does, try an external disk and a folder in your home folder, and bring the result to the owner before building the rest.
- [x] **Also Copy Backups To…** asks for a folder, and says that the files are not encrypted by LifeOS. Choosing it again shows the folder, with **Change** and **Stop Copying**.
- [x] After each backup, and once an hour, copy each backup that the folder lacks. Write to a temporary name first, and then rename.
- [x] If the folder is away, such as a disk that is not connected, the menu says "Not copied since Mon 21 Dec". The backup on this Mac still counts as made.
- [x] Never delete anything in that folder.

**You see:** choose a folder in iCloud Drive, and your backups are there.

**Verify**

- [x] Unit: which files are missing in the folder, with none, some, and all there, and with a half-written one.
- [x] Live, in LifeOS Rehearsal, with a small disk image as the other disk:
  - [x] Choose it, and every backup is copied, with the same checksums.
  - [x] Eject it and back up. The menu says so. Attach it again, and the missing one is copied within the hour, or at the next backup.
  - [x] Restore from the copy with **Choose a File…**.
  - [x] Install another Rehearsal release. The copies go on without a question from macOS.
- [x] Perf: copying 365 backups of 60 KB to an empty folder. `cp` of the same files is the baseline. It fails if the server is not healthy at any look meanwhile.

**What macOS asks**

Found on 2026-12-26 with macOS 27.0.1. A throwaway app, built and signed like LifeOS and started by launchd, wrote small text files. "New release" is the same app with another version, built and signed again, which macOS sees as other code.

| Folder | Chosen in the panel | Started again | New release, three times | An app that never chose it |
| --- | --- | --- | --- | --- |
| In iCloud Drive | No question | No question | No question | **macOS asks**, and the write waits for the answer |
| On a disk image, APFS | No question | No question | No question, also after it was ejected and attached again | No question |
| In the home folder | No question | No question | No question | No question |

- Choosing the folder in the panel is the permission. macOS keeps it with the folder, for the id of the app and not for its signature. So the panel is the only way to set the folder.
- The path is enough to remember. A bookmark worked as well, and gave nothing more.
- A child process of the app has the same permission.
- exFAT, which many external disks use, cannot rename a file only if the new name is free. `renamex_np` with `RENAME_EXCL` fails there with "Operation not supported".
- Not tried: a real external disk, a network disk, and a restart of the Mac.

**What turned out differently**

- A process of its own makes the copies: `ServerMenu --copy-backups <folder>`. A process that writes to a disk that hangs cannot end, not even with SIGKILL, until the disk answers. The menu bar program would then be stuck too, and a new release could not stop it.
- After 5 minutes without an end, the menu says that the folder does not answer. The next try to that folder starts only when the last one has ended, so at most one hangs.
- The menu has one more line while a folder is chosen: "Second copy: today, 09:12". It says how new the newest copy is. When newer backups have no copy, it becomes "Not copied since Mon 21 Dec, 09:12", with the reason under it. The program remembers the name of that backup, because the folder may be away when it starts.
- Every new backup starts a copy within about 2 seconds, also the one made before a restore. Copying stops when a restore is asked for, and goes on after it.
- The panel refuses the folder that the backups are in, because nothing would ever be copied there.
- The newest backup is copied first. A copy that was stopped leaves a `.part` file, and the next try writes over it.
- The warning triangle does not show when copies fail, because an external disk is often away.

**Measured** on 2026-12-26 on an APFS disk image, with 365 backups of 60 KB:

| | Runs | Median | Slowest run |
| --- | ---: | ---: | ---: |
| `cp`, before the change | 5 | 0.089 s | 0.140 s |
| `cp`, in turns with the copy | 5 | 0.091 s | 0.097 s |
| The copy | 5 | 0.102 s | 0.105 s |

The server was healthy at all 110 looks while 18 such copies ran one after another. A look took 17 ms with and without them. In LifeOS Rehearsal, a new backup and 365 older ones were all in the folder 1.96 s after **Back Up Now**, and the server was healthy at all 100 looks.

For these checks the hour was 20 s and the 5 minutes were 8 s. A disk was made to hang by pausing the process behind its disk image:

| While the disk hangs | Observed |
| --- | --- |
| Reading the menu | 0.08 to 0.12 s |
| **Back Up Now** | 0.50 s |
| **Restart Server**, to a healthy server | 0.93 s |
| **Restore**, to a healthy server | 1.86 and 1.94 s |
| **Stop Server and Quit** | Gone after 0.16 s, and the next start is healthy after 0.84 s |
| Copies that hang, over 50 s | One |

The missing copies were made after the disk answered again, with the same checksums. exFAT, a full disk, a half-written file, and a file with the name of a backup were tried too. The last one stayed as it was.

## PR 5. `lifeos backup`

**Depends on:** PR 3. It lands after PR 4.

**Files**

- New: `proto/lifeos/v1/backup.proto`, `crates/cli/src/backup.rs`, `crates/cli/tests/cli/backups.rs`, `mac/Sources/ServerMenu/BackupCalls.swift`, `mac/Sources/LifeOSServer/BackupSocket.swift`, `skills/lifeos/references/backups.md`, `docs/adr/0003-the-menu-bar-program-answers-backup-calls.md`
- Changed in `crates/cli`: `src/{main,args,error,target,undo}.rs`, `tests/cli/{main,coverage,failures,rig}.rs`
- Changed in `mac`: `Package.swift`, `Sources/ServerMenu/{main,Host}.swift`, `Sources/ServerSupervision/Backups.swift`
- `mac/Sources/LifeOSServer/grpc-swift-proto-generator-config.json`, which made only clients, `scripts/uninstall.sh`, `skills/lifeos/SKILL.md`, `docs/releasing.md`, `README.md`, `CHANGELOG.md`

**Build**

- [x] First, in a throwaway: a Swift server on a socket file and a Rust client that calls it, with "Application Support" in the path. If it fails, use a port on `127.0.0.1` with a secret in a file that only you can read.
- [x] Add the service to the menu bar program, with the same functions that the menu uses. Remove a socket file that a crash left before listening.
- [x] Refuse a second backup or restore while one runs, with "LifeOS is restoring a backup".
- [x] Finish a restore that was confirmed, also when the caller goes away.
- [x] Take **Cancel** for the answer after 5 minutes without one. PR 3 did it.
- [x] Add `create`, `list`, and `restore`, with `--json`. `restore` takes the start of an id, as other commands do, and `--file`.
- [x] `create` waits up to 1 minute and `restore` up to 10, because every other call stops after 2 seconds. Before it waits, `restore` says on stderr "Answer the question on your screen", but not with `--json`.
- [x] Exit with 4 and the code `cancelled` after **Cancel**, and with 3 when the menu bar program is not running.
- [x] After a restore, `lifeos undo` says that there is nothing it can take back. PR 3 deletes its file, so `restore` must not write a new one. A `create` leaves the last change as it was.
- [x] Tell agents in the skill to restore only when the user asks for it, and that the user has to answer on screen.
- [x] Write the ADR.

**You see:** `lifeos backup restore 20261226-0912 --prod` puts the question on your screen. After **Restore**, the terminal says "LifeOS is back to 2026-12-26 09:12. How it was before is 20261226-154500-before-restore."

**Verify**

- [x] Unit: the CLI against a fake service on a socket. The text and the JSON of each command, **Cancel**, a wrong and an ambiguous id, no socket file, a socket file that nobody listens on, and each target finding its own file.
- [x] Live, in LifeOS Rehearsal, with `--server 127.0.0.1:50152`:
  - [x] Create, list, change something, and restore. The data is as it was. `lifeos undo` then refuses.
  - [x] Click **Cancel**. The exit code is 4, and nothing changes.
  - [x] Press Control-C in the terminal after **Restore**. The restore still ends well.
  - [x] Run two `create` at once. One is made, and the other is refused.
  - [x] `lifeos backup list --dev` says that development has no backups.
  - [x] The socket file has mode 0600.
- [x] Perf: `lifeos backup list` with 365 backups, 50 runs. `lifeos status` on `main` is the baseline. It fails if the median is more than 50 ms above it.

**What turned out differently**

- The socket files have a folder of their own, `~/Library/Application Support/LifeOS/sockets`. The first plan had them beside the backups of prod, also the one of a rehearsal. `BackupSocket.file(host:port:)` in `LifeOSServer` gives the path in Swift.
- The two gRPC libraries talk over a socket file in a path with spaces, from Rust to Swift, and from Swift to Swift, which PR 6 needs. So the fallback was not needed.
- The menu bar program makes the socket itself and hands it to the gRPC library. It binds it as `<name>.new`, sets the mode 0600, listens, and then renames it. The folder has mode 0700. So there is no moment in which another user could open it, and a file that a crash left is replaced in one step. When a program answers there already, it keeps its file. This needs version 2.6 of `grpc-swift-nio-transport`, and LifeOS had a later one.
- The file stays when the program stops. `lifeos` then says that the icon has to be there, with exit code 3, as when there is no file. `scripts/uninstall.sh` removes it.
- `lifeos backup list --dev` exits with 4 and `refused`, because trying again never helps.
- When the caller goes away, the question stays on the screen, also when nobody has answered it yet. Raycast may stop `lifeos` when its window closes, and the restore should still be possible. The menu bar program then says on the screen how the restore ended, because nobody else does.
- For a file that is not in the folder of the backups, the question also has its path. Otherwise an agent could name a file of its own as if it were yesterday's backup.
- `lifeos` says "Answer the question on your screen" after 0.3 s and not at once, because a refusal comes sooner and has no question.
- `lifeos` looks at the list before it makes or restores a backup. So when no answer comes after that, it knows that something may have happened, and says so.
- A `create` that is refused, and a restore that failed, exit with 4 and `refused`. The data is as it was after both.
- macOS may ask whether the menu bar program may read a file in Desktop, Documents, or Downloads, when `--file` names one there. That is inferred, and was not tried.

**For PR 6 and PR 7**

- A Swift client connects with `.http2NIOPosix(target: .unixDomainSocket(path: BackupSocket.file(host:port:).path, authority: "localhost"), transportSecurity: .plaintext)`.
- The slowest calls are those that wait: `create` for up to 1 minute, and `restore` for up to 10.

**Measured** on 2026-12-26, in turns, against LifeOS Rehearsal with 365 backups, and all of it twice:

| | Runs | Median | Slowest run |
| --- | ---: | ---: | ---: |
| `lifeos status` on `main`, before the change | 50 and 50 | 6.5 and 6.4 ms | 8.6 ms |
| `lifeos status` on `main`, in turns with the next one | 50 and 50 | 7.8 and 8.1 ms | 13.9 ms |
| `lifeos backup list` | 50 and 50 | 15.2 and 16.2 ms | 19.3 ms |

It is at most 10 ms above the baseline, and the limit is 50 ms. About 5 ms of each is the start of the process. When no menu bar program is there, as with LifeOS 1.6.0, it says so after 10 ms.

## PR 6. Backups in the command palette

**Depends on:** PR 5.

**Files**

- New in `mac`: `Sources/LifeOSDomain/BackupList.swift`, `Sources/LifeOSServer/GRPCBackups.swift`, `Sources/AppScenario/{Backups,FakeKeeper}.swift`, `Tests/LifeOSDomainTests/BackupListTests.swift`
- Changed in `mac`: `Package.swift`, `Sources/LifeOSUI/{Commands,CommandPalette,AppStore,RootView,ShortcutHints}.swift`, `Sources/{LifeOS,ServerMenu}/main.swift`, `Sources/AppScenario/{main,Palette}.swift`, `Sources/AppDriving/AppDriver.swift`, `Tests/LifeOSUITests/{PaletteTests,FakeServer}.swift`
- `scripts/mac-e2e.sh`, `mac/README.md`, `docs/design.md`, `docs/releasing.md`, `README.md`, `CHANGELOG.md`

**Build**

- [x] Add **Back up now**, also found by "save", "copy", and "export". A line then says "Backed up at 09:12", or why not.
- [x] Add **Restore a backup…**, also found by "go back" and "recover". It asks "Which backup?" with a `Question`, as **Set priority…** does, and lists the newest first.
- [x] Put both in the group **App**. They work while the server is away, because the menu bar program answers them.
- [x] Leave both out when the app has no socket file, as in development.
- [x] Rank **Restore a backup…** below every other match, as commands that change an Action are.

**You see:** ⇧⌘P, "back", Return, and "Backed up at 09:12".

**Verify**

- [x] Unit: both commands with and without a socket file, with the server away, their rank for "back" and "restore", and the list of backups while typing "fri".
- [x] Live: a new scenario, `scripts/mac-e2e.sh backups`, against a fake backup service. ⇧⌘P and "back up" make a backup. "Restore", Return, and the second row ask for that backup.
- [x] Live, in LifeOS Rehearsal: restore from the palette with half a reflection typed. The app closes, opens again with the older data, and the `before-restore` backup has the text.
- [x] Perf: the time from ⇧⌘P to the first row, 20 times in the `palette` scenario, with `main` as the baseline. It fails if the median grows by more than 10 ms. The palette does not ask for the backups until you choose **Restore a backup…**.

**What turned out differently**

- "Backed up at 09:12" shows at the top center, where the shortcut hints are. The line with **Undo ⌘Z** shows on some screens only, and a backup would have taken its place. A failure stays for ten seconds.
- **Set priority…** has its answers at once, and the backups have to be looked up. So `Question` has a third kind of answers, `lookUp`. While it looks, the field is there and takes typing. A program that hangs is given up after 2 seconds.
- The palette drew every row, also those out of sight. A list of 366 backups took 1.5 s. Now it draws only the rows in sight, so it lists every backup and not only ten, and it also opens faster than on `main`.
- "yesterday", "friday", "december", and "daily" find a backup too, besides what its row says.
- When the app is in front, the question of the menu bar program was on top and had no keyboard. Now the app lets it have the keyboard, and it goes back to the app after **Cancel**. For this, `ServerMenu/main.swift` changed too.
- The commands know a third step of caution, after those that change an Action, so **Restore a backup…** is below those as well.
- `--backups <socket>` points the app at another service, as `--server` does for the server. It only says who is asked. The app has no way to answer the question.
- The first palette ended the app when you pressed Down before typing a date in **Go to a date…**. That is on `main` too, and is fixed here.

**Measured** on 2026-12-26 with release builds, in turns. The first three rows are the time from sending ⇧⌘P until macOS Accessibility finds the first row, which takes longer than drawing it:

| | Runs | Medians | Slowest run |
| --- | ---: | ---: | ---: |
| The palette on `main` | 20 and 20 | 122 and 115 ms | 128 ms |
| The palette, without backups | 20 and 20 | 75 and 76 ms | 82 ms |
| The palette, with 366 backups | 20 and 20 | 83 and 75 ms | 91 ms |
| Asking for and drawing the palette, timed in the app on `main` | 15 | 36 ms | 42 ms |
| The same, with this change | 15 | 23 ms | 27 ms |
| From Return on **Restore a backup…** to the list of 366 | 1 and 1 | 108 and 108 ms | 108 ms |

In LifeOS Rehearsal, a restore from the palette closed the app 0.2 s after **Restore**, with half a reflection typed. The server was healthy after 1.9 s, and the app was open again with the older data 4.4 s after **Restore**. The `before-restore` backup had the text. The app showed no error on the way.

## PR 7. Backups in Raycast

**Depends on:** PR 5.

**Files**

- New in `raycast`: `src/back-up-now.ts`, `src/restore-backup.tsx`, `src/calls/backups.ts`, `tests/{backups.test,backups.real.test,fake-menu}.ts`
- Changed: `raycast/package.json`, `raycast/src/{lifeos,cli,failure,toasts,words}.ts`, `raycast/src/screen.tsx`, `raycast/src/calls/{cycles,days,knowledge}.ts`, `raycast/tests/lifeos.test.ts`, `raycast/README.md`, `README.md`, `CHANGELOG.md`

**Build**

- [x] **Back Up Now** opens no window. It runs `lifeos backup create --json` and shows the result as a message.
- [x] **Restore Backup** lists the backups with their day, time, and reason. Return runs `lifeos backup restore <id> --json`, and Raycast closes so that the question is in front.
- [x] Show no second question in Raycast. Show no error after **Cancel**.
- [x] Say "Only the installed LifeOS has backups" when the extension is set to development.
- [ ] Give `create` and `restore` a longer limit in `cli.ts`, which stops every `lifeos` after 10 seconds now. Check that Raycast itself lets the restore finish after its window closes. The limits are done. The check needs a person, see below.

**You see:** type "restore" in Raycast, choose yesterday, and answer the question.

**Verify**

- [x] Unit: the calls against the JSON that the tests of PR 5 record, and the extension's own lint and build.
- [ ] Live, by a person in Raycast, with LifeOS Rehearsal: back up, restore, and **Cancel**. The extension knows only prod and development, so its `lifeos` path is set to a small script that swaps `--prod` for the address of the Rehearsal. The steps are below.
- [x] Perf: the time until **Restore Backup** shows 365 backups. **Today** on `main` is the baseline. It fails if it is more than 100 ms slower. Measured without the window of Raycast.

**The steps for the live check.** They never touch your own data. Note what **Which LifeOS** and **Path of the lifeos Command** are now, to set them back.

1. In this repository, on this branch or later: `scripts/release.sh --rehearse`. Wait for the second mountain icon in the menu bar.
2. Save the script in [raycast/README.md](../raycast/README.md#work-on-it) as `~/lifeos-rehearsal`, and run `chmod +x ~/lifeos-rehearsal`. Then `~/lifeos-rehearsal --prod backup list` prints the backups of the Rehearsal. If it prints an error, stop here.
3. In `raycast`: `npm install`, and then `npm run dev`, which puts this version of the extension into Raycast. Stop it with Control-C once LifeOS shows in Raycast.
4. In the settings of the extension, set the path to `~/lifeos-rehearsal` first, and then **Which LifeOS** to **Production**.
5. Run **Back Up Now**. Raycast says "Backed up LifeOS". `~/lifeos-rehearsal --prod backup list` has a new `manual` one.
6. Run **Add Action**, with the title "After the backup".
7. Run **Restore Backup**, and press Return on the `manual` one. Raycast closes, and one question is in front: "Go back to …?". Choose **Cancel**. No message comes, and **Today** still has the Action.
8. Do it again, and choose **Restore** at once. Raycast says "LifeOS is back to …", and **Today** no longer has the Action. Note whether that message came at the bottom of the screen.
9. Do it again, wait 2 minutes, and then choose **Restore**. Raycast has unloaded the command by then, if **Pop to Root Search** in its settings is 90 seconds or less. So the menu bar icon shows the message, and Raycast none. If neither shows one, `lifeos` outlived the command. That is a bug.
10. Set both settings back. Then run `LIFEOS_INSTANCE=rehearsal scripts/uninstall.sh`, and delete `~/lifeos-rehearsal`.

**What turned out differently**

- The documentation of Raycast says that a command is unloaded when Raycast goes back to its root search. It does not say what happens to a program that the command started. The code of Raycast 2.18.1, and a try with its own parts, show that **the program goes on**. LifeOS would then think that somebody still waits, and nobody would say how the restore ended. So `cli.ts` ends `lifeos` when Raycast unloads the command, for `restore` only. The restore goes on, and the menu bar program shows the result.
- Raycast goes back to its root search 90 seconds after its window closes, unless the user chose another time. The question may wait 5 minutes. So this happens in daily use.
- `closeMainWindow` with `PopToRootType.Suspended` is documented to prevent that. In the code of 2.18.1 it does the same as the default. The extension asks for it, and does not rely on it.
- Raycast closes half a second after Return, and not at once. A refusal comes sooner and shows in the open window. By then the question has also reached LifeOS, so nothing is lost if Raycast unloads the command when the window closes.
- The result is always a new toast. With the window closed, Raycast shows a new one at the bottom of the screen, but drops a change to an old one. No text promises that message.
- The tests have a made-up menu bar program of their own, in `tests/fake-menu.ts`, with nothing but Node.js. The real `lifeos` talks to it.
- If Raycast itself crashes or quits during a restore, `lifeos` goes on until the restore ends, and nobody shows the result. That is inferred, and was not tried. The data is all as it was, or all as in the backup.

**Measured** on 2026-12-26, in turns, 45 runs each, and all of it twice. The built commands ran in the runtime of the installed Raycast 2.18.1, from the start of the command until it hands over the rows:

| | Median | Slowest run |
| --- | ---: | ---: |
| **Today** before the change, 20 Actions | 61.5 and 83.9 ms | 216.7 ms |
| **Today** after it | 64.5 and 85.5 ms | 158.5 ms |
| **Restore Backup**, 365 backups | 72.4 and 95.4 ms | 172.0 ms |

It is 11 and 12 ms slower than **Today**, and the limit is 100 ms. This leaves out what the window does: the start of the command from the root search, and drawing the rows. The Mac was in use, which is why the second time is slower for all three. It ran with Node.js 22, and Raycast has 26.

In the same runtime, the two commands also made a backup, asked for the right one, closed the window 0.5 s after Return, stayed silent after **Cancel**, and showed a refusal. When it unloaded the command during the question, `lifeos` was gone after 32 ms.

## Not proven yet

- Whether macOS asks before the menu bar program reads a file in Desktop, Documents, or Downloads that `lifeos backup restore --file` names.
- That the real Raycast behaves as its runtime did without the window: the message at the bottom of the screen, the question in front, and `lifeos` ending with the command. The steps under PR 7 check it.
- That `lifeos undo` is harmless after a restore with `scripts/deploy.sh`, which leaves the undo file. Only `action complete`, a dropped Goal, and a removed DuoCycle were tried.

## Until then

To back up prod by hand, run this from the repository. It only reads the database:

```sh
docker exec lifeos-prod-postgres-1 pg_dump -Fc -U lifeos lifeos > ~/Library/Application\ Support/LifeOS/backups/$(date +%Y%m%d-%H%M%S)-manual.dump
```

To restore, install the version that you already have, with the backup. This backs up the current data first:

```sh
scripts/deploy.sh 1.6.0 ~/Library/Application\ Support/LifeOS/backups/<name>.dump
```
