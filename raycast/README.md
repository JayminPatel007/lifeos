# LifeOS for Raycast

Commands and Root Search widgets. They run the [`lifeos` command line](../README.md#use-the-command-line), so the extension has no rules of its own.

- **Add Action** adds an Action with a Do Date, a priority, and a Project.
- **Today** lists the Backlog and today's Actions. It completes, moves, stars, and drops them, and changes their title, priority, time, Project, NeuroBit, and Topics. The star of a Backlog Action brings it to today. An Action with a note has a mark, with the note as its tooltip, and one about a Person has theirs. What waits for someone else is under **Waiting**, and **Mark Waiting** puts it there.
- **Goals and Projects** lists your Goals by Life Aspiration. A Goal opens with its Projects and Routines. You can create and edit all three, and change their status. **Show Actions** on a Project lists its open Actions, and adds and completes them.
- **Routines** adds a Routine to today, and pauses, drops, resumes, creates, and edits Routines.
- **Log Trackers** shows today's value of each active Tracker, and records or clears it.
- **Reflect** writes the reflection of today or an earlier day.
- **DuoCycle** shows the week and the priorities, and marks one achieved or not. Start a DuoCycle in the app.
- **Weekly Review** shows what this week or the week before brought. It names the Life Aspirations with no active Goal and the Projects with no next Action, and has the form for a new Goal or Action there, unless the week is over and its review complete. It checks off the steps, writes the notes, and completes or reopens the review.
- **Guiding Principles** shows your page with its Markdown. Highlighted text is underlined, a definition list is a bold line over a list, and an image is a link to it, because Raycast has no highlight and would load the image. Write the page in the app.
- **Search Knowledge** finds words in the titles and texts of NeuroBits, People, Topics, Life Aspirations, Goals, Projects, and Actions, in interactions, and in reflections and reviews, and opens the page of each. A Project opens the page of its Goal. An Action says its day and whether it is done, dropped, or waiting, and its page completes or reopens it. A reflection or a review opens to read. The command moves Media along, rates it, and marks a NeuroBit or a Person Notable.
- **Add NeuroBit** and **Log Interaction** are forms for quick capture. Media that you finished can be added with its rating.
- **Back Up Now** makes a backup of LifeOS, without a window, and says when it is done.
- **Restore Backup** lists the backups, the newest first. Return closes Raycast, and LifeOS asks you on the screen before it goes back to one. If the restore takes longer than Raycast keeps the command, the menu bar icon says how it went.
- The **Today** widget shows the first open Actions, starred ones first, and completes them.
- The **Trackers** widget shows today's value of each active Tracker, and the **DuoCycle** widget shows the week and its priorities.

When a reflection or the notes of a review changed elsewhere while you typed, nothing is overwritten. The form keeps your text, shows the newer one, and lets you load it or put it above yours.

## Install it

You need Node.js 22.22.2 or later, and an installed LifeOS that has `~/.local/bin/lifeos`. In this folder:

```sh
npm install
npm run dev
```

`npm run dev` adds the extension to Raycast. Stop it with Control-C once LifeOS shows in Raycast. The extension stays.

Then, in Raycast:

1. Open the settings of the LifeOS extension, and set **Which LifeOS** to **Production**. It starts as Development, so nothing touches your own data before that. The commands say **Development Data** in their title until you do.
2. Run **Manage Widgets**, and add **Today**, **Trackers**, and **DuoCycle**.

After an update of this folder, run both commands again.

## Work on it

Build the command line and start the development server from the repository root, with `cargo build -p cli` and `scripts/dev.sh`. In the extension's settings, keep **Development**, and set **Path of the lifeos Command** to the full path of `target/debug/lifeos`.

| Command             | Does                                                                                                                                                                                       |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `npm run build`     | Builds into `dist` and checks the types. The first build also writes `raycast-env.d.ts`, which the types need                                                                              |
| `npm run lint`      | ESLint and Prettier                                                                                                                                                                        |
| `npm test`          | The unit tests, with programs in place of `lifeos`                                                                                                                                         |
| `npm run test:real` | The real `lifeos`, with a server on a database of its own, and with a made-up menu bar program for the backups. Run `cargo build -p cli -p server` and `docker compose up -d --wait` first |

Development has no backups. To try those two commands, install [LifeOS Rehearsal](../docs/releasing.md#release), save this as a file, and make it executable with `chmod +x`:

```sh
#!/bin/sh
# For Raycast. It reaches LifeOS Rehearsal in place of prod, and nothing else.
[ "$1" = --prod ] || { echo "set Which LifeOS to Production" >&2; exit 2; }
shift
exec "$HOME/Applications/LifeOS Rehearsal.app/Contents/Helpers/lifeos" --server 127.0.0.1:50152 "$@"
```

Set **Path of the lifeos Command** to that file first, and then **Which LifeOS** to **Production**. Every command of the extension then uses the Rehearsal. Set both back at the end.

Raycast leaves a program running when it unloads the command that started it. LifeOS says on the screen how a restore went only when nobody waits for it any more. So `restoreBackup` ends `lifeos` together with its command, and a script in front of `lifeos` needs the `exec`.

Keep `-o dist` in the build script. Without it, `ray build` writes into Raycast itself.
