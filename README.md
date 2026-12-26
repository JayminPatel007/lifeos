# LifeOS

LifeOS is a Mac app modeled on August Bradley's PPV Pro. It has two processes:

- `server` owns a Postgres database that runs in Docker and serves a gRPC API with tonic.
- `LifeOS`, in `mac/`, is a native Swift app that talks to the server over gRPC.

`lifeos`, in `crates/cli`, is a command line for the same server. See [Use the command line](#use-the-command-line).

The terms the app uses, such as Action, Focus Zone, and DuoCycle, are defined in [GLOSSARY.md](GLOSSARY.md). The design of every screen is in [docs/design.md](docs/design.md). The finished build plans are in [docs/archive](docs/archive/).

## Prerequisites

- **Rust.** `rust-toolchain.toml` pins Rust 1.100.1, and `rustup` installs it on the first `cargo` command. Make sure `~/.cargo/bin` is on your `PATH`:

  ```sh
  export PATH="$HOME/.cargo/bin:$PATH"
  ```

- **macOS 15 or later, with Swift 6.** Xcode or its Command Line Tools have it. `xcode-select --install` installs the tools alone. If you use Xcode, accept its license once with `sudo xcodebuild -license`.
- **Docker Desktop**, running. Postgres runs in Docker through `compose.yaml`.
- You do **not** need to install `protoc`. The Rust build uses `protox`, and the Swift build compiles its own copy.

## Use it every day

`scripts/release.sh 1.0.0` builds `LifeOS.app` from GitHub's `main`, installs it in `~/Applications`, and starts its server at every login, with an icon in the menu bar. It has its own database, apart from development. [docs/releasing.md](docs/releasing.md) covers the daily backups, a second copy of them on another disk or in iCloud Drive, restoring one, releases, and moving to another Mac.

## Develop

`scripts/dev.sh` does the steps below in one command: Postgres, the server, and the app, titled LifeOS Dev. Quit the app to stop the server.

## Start the development app step by step

Run every command from the repository root.

### 1. Start Postgres

```sh
docker compose up -d --wait
```

This starts `postgres:17` on `127.0.0.1:55432` with user, password, and database all set to `lifeos`. The `--wait` flag returns once the healthcheck passes. The data lives in the `pgdata` Docker volume, so it survives restarts.

### 2. Point the server at the database

The server reads the database URL from `DATABASE_URL`:

```sh
export DATABASE_URL=postgres://lifeos:lifeos@127.0.0.1:55432/lifeos
```

### 3. Start the server

In the same terminal:

```sh
cargo run -p server -- serve --addr 127.0.0.1:50051
```

`serve` applies any pending migrations first, then listens for gRPC on the given address. The first build takes a few minutes. Leave this terminal open.

To apply migrations without starting the server, run:

```sh
cargo run -p server -- migrate
```

### 4. Start the app

Open a second terminal in the repository root:

```sh
swift run --package-path mac LifeOS
```

The first build takes a few minutes, because it compiles gRPC. The LifeOS window then opens and connects to `127.0.0.1:50051`. If the server listens on another address, pass it with `--server`:

```sh
swift run --package-path mac LifeOS --server 127.0.0.1:6000
```

The app needs no `DATABASE_URL`. Only the server talks to Postgres.

| Keys | Do |
| --- | --- |
| `⇧⌘P` | Open the command palette, to run any command by a few letters of its name, or to go to a Goal or an open Action by its title. “zen” hides all but your work, and “back up” makes a backup |
| `⌘1` to `⌘4` | Open Focus Zone, Alignment Zone, Cycles, or Knowledge |
| `⌘N` | Add an Action |
| `⌘F` | Search |
| `⇧⌘L` | Switch between dark and light |

### 5. Stop everything

1. Quit the app.
2. Press `Ctrl+C` in the server terminal.
3. Stop Postgres:

   ```sh
   docker compose down
   ```

   Your data stays in the `pgdata` volume. To delete it as well, run `docker compose down -v`. This cannot be undone.

## Use the command line

`lifeos` reads and changes LifeOS from a terminal or from another program. With the development server running, list the day:

```sh
cargo run -p cli -- today --dev
```

`cargo build -p cli` builds it as `target/debug/lifeos`. Installing LifeOS with `scripts/release.sh` links it as `~/.local/bin/lifeos`. If your shell does not find it, add that folder to your `PATH`:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

| Command | Does |
| --- | --- |
| `lifeos status` | Says whether LifeOS answers, and its version |
| `lifeos today` | Lists the Backlog, today's Actions, what waits for someone else, and what is done today, each with its id |
| `lifeos projects` | Lists the Active Projects, each with its id |
| `lifeos undo` | Takes back the last change that `lifeos` made, if it completed, moved, or dropped Actions, dropped a Goal, a Project, or a Routine, made a Life Aspiration inactive or active, or removed a DuoCycle |
| `lifeos action add "Buy milk"` | Adds an Action. `--do` sets the Do Date, `--time` the time, `--priority` the priority, and `--project` the Project |
| `lifeos action complete <id>` | Marks an Action done, today or on the day that `--on` names. `done` does the same. It takes several ids, and so do `move` and `drop`: all of them change, or none does |
| `lifeos action reopen <id>` | Opens a done or dropped Action again |
| `lifeos action move <id> --to tomorrow` | Moves an open Action to another day. `--backlog` in place of the id moves all of the Backlog |
| `lifeos action drop <id>` | Drops an open Action |
| `lifeos action list` | Lists every open Action, and those done, dropped, or due from `--from` to `--to`. `--days-only` leaves out the open ones of other days, and `--project <id>` lists one Project's |
| `lifeos action show <id>` | Shows one Action with its note and all that it links to |
| `lifeos action rename <id> "Buy oat milk"` | Changes an Action's title |
| `lifeos action priority <id> p1` | Changes its priority |
| `lifeos action time <id> 3pm` | Sets its time of day, or clears it with `--no-time` |
| `lifeos action deadline <id> friday` | Sets the last day on which it still counts, beside its Do Date, or clears it with `--no-deadline` |
| `lifeos action note <id> "Ask about pricing"` | Writes its note. `--append` adds a paragraph, and `''` clears it |
| `lifeos action link <id> --project <id>` | Links it to a Project, or to none with `--no-project` |
| `lifeos action neurobit <id> <neurobit-id>` | Sets the NeuroBit it puts to use, or clears it with `--no-neurobit` |
| `lifeos action person <id> <person-id>` | Sets the Person it is about, or clears it with `--no-person` |
| `lifeos action wait <id>` | Says that it waits for someone else, since `--since` or today. `resume <id>` ends the wait |
| `lifeos routine add-today <id>` | Puts a Routine on today's list |
| `lifeos aspiration list` | Lists the Life Aspirations. `show <id>` has one with its Goals, and `create "Health that lasts"` adds one |
| `lifeos aspiration status <id> inactive` | Makes a Life Aspiration inactive, or `active` again. An inactive one asks for nothing: its Goals keep their status, and its Routines bring no Actions |
| `lifeos goal list` | Lists the Goals, of one Life Aspiration with `--aspiration` or of one status with `--status` |
| `lifeos goal show <id>` | Shows a Goal with its Topics, Tracker, Projects, and Routines |
| `lifeos goal create "Run a 10K" --aspiration <id> --target 2027-06-30` | Adds a Goal, which is not started yet. `--starts 2027-03-01` starts it by itself that day |
| `lifeos goal edit <id> --target 2027-07-31` | Changes a Goal's title, target, start, or Life Aspiration |
| `lifeos goal status <id> active` | Starts, completes, drops, or reopens a Goal. `dropped` also drops its Projects that are not completed, and its open Actions |
| `lifeos goal tracker <id> <tracker-id>` | Names the Tracker that measures it, or none with `--no-tracker`. `--reach 20` sets the number to reach |
| `lifeos project list` | Lists the Projects of every status, or some with `--goal` and `--status`. `show <id>` has one, with every Action it has had |
| `lifeos project create "Build a base" --goal <id> --target 2027-03-31` | Adds a planned Project. `edit <id>` changes its title or target |
| `lifeos project status <id> active` | Starts, holds, completes, drops, or reopens a Project. `dropped` also drops its open Actions |
| `lifeos routine list` | Lists the Routines. `show <id>` has one |
| `lifeos routine create "Morning run" --goal <id> --days mon,wed,fri` | Adds a Routine. Without `--goal`, it is upkeep, such as a chore. `--month-day 1` brings it once a month instead, and `--starts 2027-03-01` brings nothing before that day. `edit <id>` changes its title, days, or start |
| `lifeos routine pause <id>` | Pauses a Routine. `resume` makes it active again |
| `lifeos routine drop <id>` | Drops a Routine and its open Actions, and keeps what was done |
| `lifeos pillars show` | Shows your Pillars and Purpose. `edit` changes what you name |
| `lifeos principles show` | Shows your Guiding Principles. `edit --text` or `--text-file` replaces the page, and `--append` adds to it |
| `lifeos day show` | Shows a day's success Actions and its reflection |
| `lifeos day star <action-id>` | Stars a success Action of the day. `unstar` takes the star away |
| `lifeos day reflect --reflection "Slept well."` | Writes the day's reflection |
| `lifeos duo-cycle list` | Lists every DuoCycle: the past ones, the current one, and what is planned |
| `lifeos duo-cycle show` | Shows the current DuoCycle and its priorities, or with `--on` the one of another day |
| `lifeos duo-cycle create --start 2027-01-11 --priority "Run a 10K"` | Starts a DuoCycle with 1 to 3 priorities |
| `lifeos duo-cycle move --on 2027-03-15 --to 2027-04-05` | Moves the DuoCycle that holds a day, until it begins. `remove --on <day>` removes it |
| `lifeos duo-cycle priority add "Write weekly"` | Adds a priority. `edit <n>` and `remove <n>` change one, and `achieve <n>` and `unachieve <n>` mark it |
| `lifeos duo-cycle review edit --notes "Too much at once."` | Writes about the last DuoCycle that is over, or with `--on` an earlier one. `show`, `complete`, and `reopen` work as for a week |
| `lifeos weekly-review show` | Shows the week's review and what happened on its days, or with `--week` those of another week |
| `lifeos weekly-review check pillars` | Checks off a step. `uncheck` takes the check away |
| `lifeos weekly-review edit --notes "Rest more."` | Writes the review's notes |
| `lifeos weekly-review complete` | Completes the review, which is read-only until you `reopen` it |
| `lifeos annual-review show 2026` | Shows a year's review and what happened in it |
| `lifeos annual-review edit --lessons "Start small."` | Writes the `--highlights`, the `--lessons`, or the `--next-focus`. `complete` and `reopen` work as for a week |
| `lifeos tracker list` | Lists every Tracker with its id and today's value |
| `lifeos tracker create "Sleep" --kind number --unit h --decimals 1` | Adds a Tracker. `--kind` is `number`, `scale`, or `yes-no` |
| `lifeos tracker rename <id> "Rest"` | Changes its name. `move <id> 1` puts it first, and `archive` and `restore` hide it and bring it back |
| `lifeos tracker record <id> 7.5` | Records today's value, or that of the day that `--on` names, and says which value it replaced. `clear` removes it |
| `lifeos tracker values --from <date> --to <date>` | Lists every value of those days |
| `lifeos tracker summary --from <date> --to <date>` | Shows each Tracker's average, or its yes days |
| `lifeos search "heart rate"` | Finds what has those words: Topics, NeuroBits, People, Life Aspirations, Goals, Projects, Actions of any day, interactions, reflections, and reviews. `--kind action` keeps it to one kind |
| `lifeos topic list` | Lists every Topic, and how much links to it |
| `lifeos topic show <id>` | Shows a Topic and everything that links to it |
| `lifeos topic create "Running"` | Creates a Topic. `edit <id>` changes its title or description |
| `lifeos action topics <id> --topic <id>` | Sets the Topics of an Action. `lifeos goal topics` does so for a Goal |
| `lifeos neurobit list --kind media` | Lists the NeuroBits. `--stage` lists the Media at one stage |
| `lifeos neurobit show <id>` | Shows a NeuroBit with its text |
| `lifeos neurobit create "Why We Sleep" --kind media` | Creates a NeuroBit. `--stage completed --rating 4` saves a book you finished. `edit <id>` changes its title, URL, text, or Topics |
| `lifeos neurobit stage <id> completed` | Moves Media to another stage |
| `lifeos neurobit rate <id> 4` | Rates completed Media, or clears its rating with `--no-rating` |
| `lifeos person list` | Lists the People, with the day of the last interaction |
| `lifeos person show <id>` | Shows a Person with their note and every interaction |
| `lifeos person create "Ana Silva"` | Creates a Person. `edit <id>` changes their name, note, or Topics |
| `lifeos interaction list` | Lists the interactions of the last 30 days, or since `--from` |
| `lifeos interaction add <person-id> --note "Called"` | Adds an interaction. `edit <id>` changes its day, note, or Topics |
| `lifeos notable list` | Lists what you marked Notable. `--year` lists one year |
| `lifeos notable mark goal <id>` | Marks an Action, Goal, Project, NeuroBit, or Person Notable. `edit <id>` changes its note, and `unmark <id>` removes the mark |
| `lifeos backup list` | Lists the backups of the installed LifeOS. `create` makes one now |
| `lifeos backup restore <id>` | Goes back to a backup. LifeOS asks you on the screen first, always. `--file <path>` takes one from another place. Raycast has both too, as **Back Up Now** and **Restore Backup** |

For Tab to complete the commands and their flags in zsh, add this line to `~/.zshrc`, after the one with `compinit`. The install changes none of your shell's files:

```sh
eval "$(lifeos completions zsh)"
```

For bash, add `eval "$(lifeos completions bash)"` to `~/.bash_profile`, and for fish `lifeos completions fish | source` to `~/.config/fish/config.fish`. A new release brings its own commands without another step. `lifeos completions` needs none of the flags below.

Every other command needs exactly one of these, so that nothing changes your own data by accident:

- `--prod` for the installed app, with your own data
- `--dev` for the development server
- `--server <ip:port>` for any other server, such as one for a test. `--today <date>` then sets the day it takes as today.

A date is `today`, `tomorrow`, `+2d`, `'in 3 weeks'`, or `YYYY-MM-DD`. A day to plan for, such as in `--do`, `action move --to`, `action deadline`, `--target`, or `--start`, can also be a weekday: `monday` is the first one from today on, and `'next monday'` is the one in next week. A day in the past can also be `yesterday`. A day something was done, such as in `lifeos action complete --on`, takes only `today`, `yesterday`, or a full date. A time is `15:30`, `3pm`, or `'3:30 pm'`. The answer has the full date. [docs/dates.md](docs/dates.md) says how each is read.

An `<id>` can be the start of one, of at least 4 characters, when only one thing of that kind has it: `lifeos action complete 0198b1c2`. When several do, the error lists them, and nothing changes. What was added within the same minute starts with the same 8 characters, so type a few more for it.

`lifeos undo` takes back one change, the last that `lifeos` made on that server, also from Raycast or an AI agent. It covers `action complete`, `action move`, and `action drop`, of one Action or several, `goal status` and `project status` with `dropped`, `routine drop`, `aspiration status`, and `duo-cycle remove`. Everything the change took along comes back too, such as stars. When the last change was any other one, or when an Action changed since, it says so and does nothing. After you restore a backup, there is nothing to take back, and making one leaves the last change as it was. **Undo** in the app is separate. [docs/releasing.md](docs/releasing.md#the-command-line-and-the-skill) says where the last change is kept.

`lifeos action add --help` lists the priorities.

A long text has two flags, such as `--reflection "<text>"` and `--reflection-file <path>`, where `-` is stdin. `--append` adds the text as a paragraph after what is there.

What links to Topics takes `--topic <id>`, repeated for more, to replace all its Topics, `--add-topic` and `--remove-topic` to change some, and `--no-topics` to unlink them all.

Two programs can change the same text at once. The JSON of a `show`, such as `lifeos day show`, has a `version`. Pass it back as `--if-version` to save only if nothing changed meanwhile.

With `--json`, a command prints one JSON document, and an error is JSON on stderr. The exit code says what happened:

| Exit code | Meaning |
| --- | --- |
| 0 | It worked |
| 1 | Something else failed |
| 2 | The arguments are wrong, and nothing was sent |
| 3 | LifeOS did not answer. An `action add` or a `create` may have landed all the same. The error gives an id: run the same command again with `--id` and that id, and it is added once |
| 4 | LifeOS refused, such as for an id it does not know. With the code `stale`, the text changed after you read it, and nothing was saved. With `cancelled`, you chose **Cancel** for a restore |

### Ask an AI agent

Installing LifeOS also gives Claude Code, Codex, Cursor, and Gemini CLI [a skill](skills/lifeos/SKILL.md) for `lifeos`. Ask one of them "What should I do today?" or "Add a call with the bank tomorrow". [docs/releasing.md](docs/releasing.md#the-command-line-and-the-skill) says where the links are.

To let Claude Code read LifeOS without asking you each time, add this to `~/.claude/settings.json`. It still asks before it changes anything, and before it reads a private text, such as a reflection or a review. `lifeos search` is left out on purpose, because it shows lines of those texts:

```json
{
  "permissions": {
    "allow": [
      "Bash(lifeos today *)", "Bash(lifeos projects *)", "Bash(lifeos status *)", "Bash(lifeos action list *)", "Bash(lifeos action show *)",
      "Bash(lifeos aspiration list *)", "Bash(lifeos aspiration show *)", "Bash(lifeos goal list *)", "Bash(lifeos goal show *)",
      "Bash(lifeos project list *)", "Bash(lifeos project show *)", "Bash(lifeos routine list *)", "Bash(lifeos routine show *)",
      "Bash(lifeos pillars show *)", "Bash(lifeos duo-cycle show *)", "Bash(lifeos duo-cycle list *)", "Bash(lifeos tracker list *)",
      "Bash(lifeos topic list *)", "Bash(lifeos topic show *)", "Bash(lifeos neurobit list *)", "Bash(lifeos neurobit show *)",
      "Bash(lifeos person list *)", "Bash(lifeos notable list *)", "Bash(lifeos backup list *)"
    ]
  }
}
```

## Run the tests

The domain tests, in Rust and in Swift, need nothing else running:

```sh
cargo test -p domain
swift test --package-path mac
```

Server tests and end-to-end scenarios need Postgres from step 1. They create their own databases, so they do not touch your data.

```sh
cargo test -p server
```

The tests of the command line run the real `lifeos` against the real server, so build the server first:

```sh
cargo build -p server
cargo test -p cli
```

The test of backups starts a Postgres of its own and removes it at the end:

```sh
scripts/backup-test.sh
```

The Mac scenarios drive the real app against the real server and save screenshots to `artifacts/e2e/mac/`. Your terminal needs Accessibility permission, in System Settings > Privacy & Security, and the screen must be unlocked. [mac/README.md](mac/README.md) lists the scenarios.

```sh
scripts/mac-e2e.sh
```

To see whether a change made something slower, compare the current commit with the last release. [docs/performance](docs/performance/README.md) has the report of each release.

```sh
scripts/perf.sh compare
```

## Troubleshooting

| Problem | Fix |
| --- | --- |
| `cargo: command not found` | Add `~/.cargo/bin` to your `PATH`. See Prerequisites. |
| `Cannot connect to the Docker daemon` | Start Docker Desktop, then run step 1 again. |
| `DATABASE_URL is not set` | Run the `export` in step 2 in the terminal that runs the server. |
| Port `55432` is already in use | Stop whatever holds the port, or change the host port in `compose.yaml` and in `DATABASE_URL`. |
| `You have not agreed to the Xcode license agreements` | Run `sudo xcodebuild -license`. |
| The app opens but shows no data | Check that the server is running and that `--server` matches its `--addr`. |

## Repository layout

```
proto/lifeos/v1/    the gRPC contract
crates/domain/      the pure domain model, with no I/O
crates/proto/       code generated from the .proto files
crates/server/      the server binary: application services, Postgres repositories, gRPC services, migrations
crates/cli/         the lifeos command line
crates/perf/        compares the speed of two builds, and writes the report of a release
mac/                the Swift app, its rules, and its end-to-end scenarios
raycast/            the Raycast extension, which runs lifeos
skills/lifeos/      the skill that tells AI agents how to use lifeos
scripts/dev.sh      runs the development app
scripts/release.sh  releases main as the installed app
scripts/backup.sh   saves the database to a file, and restores one. deploy.sh and the menu bar program run it
scripts/backup-test.sh  tests backup.sh
scripts/perf.sh     measures two builds in turns, before and after a release
scripts/mac-e2e.sh  runs the Mac scenarios
scripts/user-test.sh  lets agents use the app, for the /user-test skill
docs/               the design, the decisions, and research notes
docs/archive/       plans that are finished
```
