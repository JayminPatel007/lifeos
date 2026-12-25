# Daily use and development, side by side

LifeOS runs twice on one Mac. They share no port, database, or setting, so nothing you do in development reaches the data you live in.

| | Prod | Development |
| --- | --- | --- |
| Open it with | `~/Applications/LifeOS.app` | `scripts/dev.sh` |
| Window title | LifeOS | LifeOS Dev |
| Server | `127.0.0.1:50151`, started at login | `127.0.0.1:50051`, while `dev.sh` runs |
| Postgres | `127.0.0.1:55433`, volume `lifeos-prod_pgdata` | `127.0.0.1:55432`, volume `lifeos-ppv_pgdata` |
| Code | A tagged release | Your checkout |
| Reminders | Given, once you turn them on | Never, and a rehearsal gives none either |

A build that `scripts/bundle.sh` did not make is always development. [`scripts/instance.sh`](../scripts/instance.sh) holds every name and port.

## Reminders

Only the prod app gives reminders, so one Mac never gives the same one twice, or one for test data. `scripts/instance.sh` decides it, and `LifeOSReminds` in the app's `Info.plist` says it. With `--server` or `--today` prod gives none either.

macOS keeps the reminders and shows them while the app is closed. The app brings them up to date when something changes in it, when it becomes active, and once a minute while it is open. So what you change with `lifeos` or Raycast while the app is closed changes the reminders when you open it next.

## The menu bar icon

`LifeOS Server`, inside the app, runs the prod server. launchd starts it at login and again if it crashes. It opens Docker if it is off, starts Postgres, starts the server, and checks it every two seconds.

| Icon | Means |
| --- | --- |
| Filled mountains | The server and its database answer. The menu shows the version |
| Outlined mountains | Starting, or restoring a backup |
| Warning triangle | Something is down, or backups fail and the newest is more than 3 days old. The menu says what, and it keeps trying |

Docker is opened once per login. If you quit Docker later, the icon says so and leaves it off until you choose **Restart Server**. **Stop Server and Quit** lasts until the next login. The log is `~/Library/Logs/LifeOS/server.log`.

## Backups

The menu bar program backs up the database the first time each day that the server is healthy. If the Mac was off for a week, it makes one backup, not seven. **Back Up Now** in the menu, or **Back up now** in the command palette of the app, makes one at any time. You can keep working while it runs.

The menu says when the last one was made, such as “Last backup: today, 09:12”, or why it failed. After a failure, the next daily try is an hour later. **Back Up Now** tries at once.

**Show Backups** opens the folder, `~/Library/Application Support/LifeOS/backups`. The name of each file says when and why it was made, such as `20261226-091200-daily.dump`. LifeOS never deletes one. [`scripts/backup.sh`](../scripts/backup.sh) reads each new backup in full before it keeps it, and only your user account can open the file.

**Restart Server** does not stop a backup that is running. **Stop Server and Quit** waits up to 3 seconds for it, and then ends it without leaving half a file.

### A second copy

The backups are on the same disk as the data, so a failed disk takes both. **Also Copy Backups To…** in the menu keeps a copy of every backup in a folder that you choose, such as one in iCloud Drive or on another disk. It copies those you have already, then each new one a few seconds after it is made. **LifeOS does not encrypt the files**, and they hold everything you enter, private texts included. Whoever can open the folder can read them.

The menu says how new the copies are, such as “Second copy: today, 09:12”. When the folder is away, such as on a disk that is not connected, it says “Not copied since Mon 21 Dec, 09:12” and why. The backup on this Mac is made all the same. LifeOS tries again with each new backup, and once an hour. The warning triangle does not show for this.

LifeOS remembers the folder in every later release. Choose **Also Copy Backups To…** again to see it, to change it, or to stop copying. LifeOS never deletes or replaces a backup there, also not when you stop. A file that ends in `.part` is a copy that was not finished, and the next try finishes it.

If macOS asks whether LifeOS may use the folder, allow it, or choose the folder again. That can happen when you delete the folder in iCloud Drive and make a new one with the same name.

To restore one of these copies, choose **Restore**, then **Choose a File…**.

### Restore a backup

**Restore** in the menu lists the ten newest backups. **Choose a File…** takes any other, such as one from another Mac. **Restore a backup…** in the command palette of the app lists all of them. LifeOS asks before it changes anything, and an answer that does not come within 5 minutes counts as **Cancel**.

Then it closes the app, which saves what you typed, and stops the server. It backs up what you have now as `before-restore`, and goes back to the backup you chose. The app opens again if it was open. To change your mind, restore the `before-restore` backup.

- If the app asks about text that it cannot save and you choose **Go back**, nothing is restored. The same happens when the app is still open after a minute.
- If something goes wrong, your data is as it was, and a message says why. The files that LifeOS refuses are [the same as for an install](#go-back).
- **Stop Server and Quit** ends a restore, and so does shutting down the Mac. Your data is then as it was. If the old and the new data are changing places at that moment, LifeOS finishes that step first, and you have the backup.
- After a restore, `lifeos undo` has nothing to take back.

### From the command line

```sh
lifeos backup create --prod
lifeos backup list --prod
lifeos backup restore 20261226-0912 --prod
```

`restore` takes the id of a backup, or the start of one, and `--file <path>` takes a file from another place. It puts the same question on your screen as the menu does, waits for your answer and for the restore, and then says how to come back. **Only you can answer it.** No flag skips the question, so an AI agent cannot replace your data by mistake. If you stop the command with Control-C, the question stays. Once you choose **Restore** there, the restore goes on to its end, and a message on the screen says how it went.

The menu bar program answers these commands, so its icon has to be there. The server does not have to run. `lifeos` finds it by a socket file in `~/Library/Application Support/LifeOS/sockets`, which only your user account can open. Each installation has its own there, named after the address of its server, so `--prod` never reaches a rehearsal. Development has no backups.

If the file is in your Desktop, Documents, or Downloads folder, macOS may ask whether LifeOS may read it. **Choose a File…** in the menu does not need that.

Without a screen, such as over SSH, nobody can answer. [Go back](#go-back) says how to install a version with a backup instead.

### Move to another Mac

1. On the old Mac, choose **Back Up Now**, and then **Show Backups**. Copy the newest file to the new Mac. If the old Mac is gone, take the newest file from your [second copy](#a-second-copy).
2. On the new Mac, install Docker Desktop and the other [prerequisites](../README.md#prerequisites), and clone this repository.
3. On the new Mac, [release LifeOS](#release), which builds the app there. Use the version that the old Mac has. If `main` has changed since that release, the script tells you to pick the next one.

4. In the menu bar icon, choose **Restore**, then **Choose a File…**, and choose the file.

The settings of the app, such as the theme, do not move with it.

## The command line and the skill

The app contains the `lifeos` command and an [Agent Skill](https://agentskills.io) that tells AI agents how to use it. Installing prod links both, so that shells and agents find them:

| Link | Leads to, in `~/Applications/LifeOS.app` | Read by |
| --- | --- | --- |
| `~/.local/bin/lifeos` | `Contents/Helpers/lifeos` | Your shell, agents, Raycast |
| `~/.agents/skills/lifeos` | `Contents/Resources/skills/lifeos` | Codex, Cursor, Gemini CLI |
| `~/.claude/skills/lifeos` | `Contents/Resources/skills/lifeos` | Claude Code |

If something else is already at one of these paths, such as a file or folder of your own, or a link to another place, it stays, and the install prints a warning that says what is there. Move it away and run `scripts/links.sh make` to get the link. A problem with a link never stops an install or puts the old app back.

`lifeos` keeps the last change it made, for `lifeos undo`, in `~/Library/Application Support/LifeOS/undo`. Each server has a file of its own there, named after its address, so prod, development, and a rehearsal never mix. Only you can read it, because it can hold text of yours, such as the priorities of a DuoCycle. `LIFEOS_UNDO_DIR` names another folder, as the tests do. You can delete the files at any time. Then there is nothing to take back. Restoring a backup deletes the one of its server, because that change is not in the restored data.

A rehearsal makes no links and removes none. [`scripts/links.sh`](../scripts/links.sh) holds these rules.

## Release

1. Merge your work to `main` on GitHub.
2. Run a rehearsal if the change is risky, such as a migration. It installs the current commit as a third app, LifeOS Rehearsal, with an empty database of its own:

   ```sh
   scripts/release.sh --rehearse
   LIFEOS_INSTANCE=rehearsal scripts/uninstall.sh
   ```

3. See whether something got slower than in the last release, and fix what matters to you:

   ```sh
   scripts/perf.sh compare
   ```

4. Release. Give each release a new version:

   ```sh
   scripts/release.sh 1.2.0
   ```

5. Write the performance report of the release, and commit it. [performance/README.md](performance/README.md) says how to read it:

   ```sh
   scripts/perf.sh report 1.2.0
   ```

`release.sh` takes GitHub's `main` into a checkout of its own in `~/Library/Caches/LifeOS`, so uncommitted work is neither released nor touched. It runs the tests, builds the app, pushes the tag `v1.2.0`, and installs it. If a test fails, nothing is tagged or installed. If LifeOS is open, it waits for you to quit it.

Before it installs, it makes a [backup](#backups) of the prod database. If the new server is not healthy within a minute, the old app and the backup come back.

## Go back

Every release stays in `~/Library/Application Support/LifeOS/releases`. To install an old one again:

```sh
scripts/deploy.sh 1.1.0
```

An old server refuses a database that a newer one has migrated, and the script then puts the newer app back. To go back over a migration, name the backup made before it. **This loses everything entered since that backup:**

```sh
scripts/deploy.sh 1.1.0 ~/Library/Application\ Support/LifeOS/backups/20270104-090000-before-1.2.0.dump
```

The backup is loaded beside your data and brought up to the version you install. Only then do the two change places, in one step. So a restore that fails or is killed never leaves you without data. The script refuses these files, says why, and starts the app you had, with its data:

- a file that is damaged or cut short, or that is not a backup
- a dump of a database that is not LifeOS
- a backup from a newer LifeOS than the version you install

Going back to a release without the command or the skill, such as 1.3.0, also removes their links. The next release that has them makes them again.

## Uninstall

```sh
scripts/uninstall.sh
```

This removes the app, its login item, and the links that lead into it. The database, the backups, and the releases stay. The script says where they are.

## Limits

- Backups stay on this Mac until you choose a folder for a [second copy](#a-second-copy). Until then, if its disk fails, they are lost with the data.
- The app is signed for this Mac only. A copy of it on another Mac would need a Developer ID, so [build it there](#move-to-another-mac).
