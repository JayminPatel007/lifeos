# LifeOS for Raycast

Commands and a Root Search widget. They run the [`lifeos` command line](../README.md#use-the-command-line), so the extension has no rules of its own.

- **Add Action** adds an Action with a Do Date, a priority, and a Project.
- **Today** lists the Backlog and today's Actions. It completes, moves, stars, and drops them, and changes their title, priority, time, Project, NeuroBit, and Topics. The star of a Backlog Action brings it to today.
- **Goals and Projects** lists your Goals by Life Aspiration. A Goal opens with its Projects and Routines. You can create and edit all three, and change their status.
- **Routines** adds a Routine to today, and pauses, resumes, creates, and edits Routines.
- **Log Trackers** shows today's value of each active Tracker, and records or clears it.
- The **Today** widget shows the first open Actions, starred ones first, and completes them.

## Install it

You need Node.js 22.22.2 or later, and an installed LifeOS that has `~/.local/bin/lifeos`. In this folder:

```sh
npm install
npm run dev
```

`npm run dev` adds the extension to Raycast. Stop it with Control-C once LifeOS shows in Raycast. The extension stays.

Then, in Raycast:

1. Open the settings of the LifeOS extension, and set **Which LifeOS** to **Production**. It starts as Development, so nothing touches your own data before that. The commands say **Development Data** in their title until you do.
2. Run **Manage Widgets**, and add **Today**.

After an update of this folder, run both commands again.

## Work on it

Build the command line and start the development server from the repository root, with `cargo build -p cli` and `scripts/dev.sh`. In the extension's settings, keep **Development**, and set **Path of the lifeos Command** to the full path of `target/debug/lifeos`.

| Command             | Does                                                                                                                                |
| ------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| `npm run build`     | Builds into `dist` and checks the types. The first build also writes `raycast-env.d.ts`, which the types need                       |
| `npm run lint`      | ESLint and Prettier                                                                                                                 |
| `npm test`          | The unit tests, with programs in place of `lifeos`                                                                                  |
| `npm run test:real` | The real `lifeos` and server on a database of their own. Run `cargo build -p cli -p server` and `docker compose up -d --wait` first |

Keep `-o dist` in the build script. Without it, `ray build` writes into Raycast itself.
