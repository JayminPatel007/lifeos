# Daily use and development, side by side

LifeOS runs twice on one Mac. They share no port, database, or setting, so nothing you do in development reaches the data you live in.

| | Prod | Development |
| --- | --- | --- |
| Open it with | `~/Applications/LifeOS.app` | `scripts/dev.sh` |
| Window title | LifeOS | LifeOS Dev |
| Server | `127.0.0.1:50151`, started at login | `127.0.0.1:50051`, while `dev.sh` runs |
| Postgres | `127.0.0.1:55433`, volume `lifeos-prod_pgdata` | `127.0.0.1:55432`, volume `lifeos-ppv_pgdata` |
| Code | A tagged release | Your checkout |

A build that `scripts/bundle.sh` did not make is always development. [`scripts/instance.sh`](../scripts/instance.sh) holds every name and port.

## The menu bar icon

`LifeOS Server`, inside the app, runs the prod server. launchd starts it at login and again if it crashes. It opens Docker if it is off, starts Postgres, starts the server, and checks it every two seconds.

| Icon | Means |
| --- | --- |
| Filled mountains | The server and its database answer. The menu shows the version |
| Outlined mountains | Starting |
| Warning triangle | Something is down. The menu says what, and it keeps trying |

Docker is opened once per login. If you quit Docker later, the icon says so and leaves it off until you choose **Restart Server**. **Stop Server and Quit** lasts until the next login. The log is `~/Library/Logs/LifeOS/server.log`.

## Release

1. Merge your work to `main` on GitHub.
2. Run a rehearsal if the change is risky, such as a migration. It installs the current commit as a third app, LifeOS Rehearsal, with an empty database of its own:

   ```sh
   scripts/release.sh --rehearse
   LIFEOS_INSTANCE=rehearsal scripts/uninstall.sh
   ```

3. Release. Give each release a new version:

   ```sh
   scripts/release.sh 1.2.0
   ```

This takes GitHub's `main` into a checkout of its own in `~/Library/Caches/LifeOS`, so uncommitted work is neither released nor touched. It runs the tests, builds the app, pushes the tag `v1.2.0`, and installs it. If a test fails, nothing is tagged or installed. If LifeOS is open, it waits for you to quit it.

Before it installs, it backs up the prod database to `~/Library/Application Support/LifeOS/backups`. If the new server is not healthy within a minute, the old app and the backup come back.

## Go back

Every release stays in `~/Library/Application Support/LifeOS/releases`. To install an old one again:

```sh
scripts/deploy.sh 1.1.0
```

An old server refuses a database that a newer one has migrated, and the script then puts the newer app back. To go back over a migration, name the backup made before it. **This loses everything entered since that backup:**

```sh
scripts/deploy.sh 1.1.0 ~/Library/Application\ Support/LifeOS/backups/20270104-090000-before-1.2.0.dump
```

## Limits

- Backups are made only when you deploy, and they stay on this Mac.
- The app is signed for this Mac only. Another Mac needs a Developer ID.
