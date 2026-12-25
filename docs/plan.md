# LifeOS build plan

LifeOS is a Rust desktop app modeled on August Bradley's PPV Pro. A `server` process owns a Postgres database that runs in Docker. An egui `client` process talks to the server over gRPC with tonic. The model of PPV Pro comes from `docs/research/ppv-pro.md`.

This plan covers three phases in detail:

- Phase 0 builds the workspace and the end-to-end test rig.
- Phase 1 is slice 1, the Focus Zone. It is the daily dashboard where you create, schedule, and complete today's Actions.
- Phase 2 is slice 2, the Life Aspiration dashboard. It shows one aspiration with its Goals, and each Goal with its Projects.

Phases 3 to 6 are an outline only. Each gets its own detailed plan after the phase before it lands.

## How a slice is done

A slice is done only when all of these are true:

1. Its scripted end-to-end scenario passes on `scripts/e2e.sh <scenario>`.
2. The scenario ran against the real stack. That means the `server` binary as its own process, Postgres in Docker, real gRPC, and the `client` crate's real `App` type.
3. The screenshots that the scenario wrote to `artifacts/e2e/<scenario>/` were shown to you in chat.
4. You reviewed the interaction. Every PR that changes an interaction waits for your review before merge.

### What "drives the real app" means here

The scenario uses `egui_kittest` 0.38. It builds the client's `App` with `Harness::builder().build_eframe(...)`. Then it finds widgets by their accessibility labels, clicks them, types text, and renders PNG screenshots with `wgpu`. The only part that is not the shipped binary is the window host. `client/src/main.rs` calls `eframe::run_native` with the same `App`, and the test calls `build_eframe` instead.

A throwaway prototype in `/tmp/ppv-proto` confirmed that this works on this Mac. The test typed a title, clicked **Add task**, and waited for a background thread to deliver the task, which is the same path a gRPC reply takes. Then it checked the box and saved a screenshot. It passed in 0.35 seconds after a 31-second first build. One finding: a text field must get `focus()` before `type_text` reaches it.

Open decision (D1): add a binary smoke check per slice? The check would launch the real `client` binary, wait for its window, and save it with `screencapture -l`. That proves the shipped window opens and shows the same data. It needs Screen Recording permission for the terminal, and it does not click anything. Recommendation: add it at the end of each slice, not each PR.

## Decisions already made

| Topic | Decision | Source |
| --- | --- | --- |
| Slice 2 | A Life Aspiration dashboard, because PPV Pro has no Pillar dashboard | You, at checkpoint 1 |
| Completing an Action | A Done state plus a completion date. The Focus Zone shows backlog, today, and future labels. | You, at checkpoint 1 |
| Phase order | Cycles, then the Knowledge Zone, then Notables. The AI Layer and specialty pipelines are out of scope. | You, at checkpoint 1 |
| UI word for a task | "Action", which is the PPV Pro term | `docs/research/ppv-pro.md` |
| Focus Zone sort order | Urgent, Scheduled, Priority 1, Priority 2, Priority 3, Priority 4, Quick, then Reminder. Inside one priority, older Do Dates come first. | LifeOS decision. Bradley names only the top row. |
| What "today" means | The client sends its local calendar date in each Focus Zone request. The server never reads a clock for "today". | LifeOS decision. It keeps the server free of time zones and lets a test fix the date. |
| Goal and Project dates | Each needs a target date, because Bradley calls both "time bound" | `docs/research/ppv-pro.md` |
| GPR | Goal, Project, and Routine are separate aggregates in the domain. One Notion database is a Notion constraint, not a domain rule. | LifeOS decision |
| Proto compiler | `protox`, a protobuf compiler written in Rust, feeds `tonic-prost-build`. No `protoc` install is needed. | Rust-only constraint. `protoc` is not installed. |

## Prerequisites

- Start Docker Desktop. The Docker daemon was not running on 2026-12-19.
- Put `~/.cargo/bin` on `PATH`. Rust 1.100.1 is installed there, but the shell does not find `cargo` by default.

## Workspace layout

```
lifeos-ppv/
	Cargo.toml                 workspace
	compose.yaml               postgres:17 service with a healthcheck
	proto/lifeos/v1/*.proto    the gRPC contract
	crates/domain/             pure domain model. No tonic, sqlx, egui, or tokio.
	crates/proto/              generated tonic code (build.rs with protox)
	crates/server/             binary. Application services, sqlx repositories, tonic services, migrations.
	crates/client/             lib and binary. The eframe App, plus a gRPC worker on a tokio thread.
	crates/e2e/                end-to-end scenarios. Boots Postgres and the server, drives the client App.
	scripts/e2e.sh             one command per scenario
	artifacts/e2e/             screenshots (git-ignored)
	GLOSSARY.md                the PPV Pro terms used in code
```

Dependencies point inward. `server` and `client` depend on `domain` and `proto`. `domain` depends on nothing in the workspace.

The client UI thread never blocks on the network. `App` sends commands over a channel to a worker thread that owns a tokio runtime and the tonic client. The worker sends results back and calls `ctx.request_repaint()`. The prototype used this same pattern.

## Data shape for slices 1 and 2

```rust
// crates/domain. Every id is a UUIDv7 that the client creates, so a retried create lands once.
struct ActionId(Uuid); struct GoalId(Uuid); struct ProjectId(Uuid); struct LifeAspirationId(Uuid);
struct Title(String);            // trimmed, 1 to 200 characters. Parsed once at the boundary.

enum Priority { Urgent, Scheduled, P1, P2, P3, P4, Quick, Reminder }   // derives Ord as the sort order
enum ActionState { Open, Done { completed_on: NaiveDate } }
struct Action { id: ActionId, title: Title, do_date: NaiveDate, priority: Priority,
                project: Option<ProjectId>, state: ActionState }
impl Action {
	fn create(id, title, do_date, priority) -> Action
	fn reschedule(&mut self, to: NaiveDate) -> Result<(), ActionError>   // a Done Action cannot be rescheduled
	fn complete(&mut self, on: NaiveDate)                                // completing twice keeps the first date
	fn reopen(&mut self)
}
enum Timing { Backlog, Today, Future }                                  // derived. Never stored.
fn timing(do_date: NaiveDate, today: NaiveDate) -> Timing

struct FocusView { open: Vec<(Action, Timing)>, completed_today: Vec<Action> }  // the Focus Zone query result

enum Activity { Active, Inactive }
struct LifeAspiration { id, title: Title, why: String, activity: Activity }
enum GoalStatus { NotStarted, Active, Completed, Dropped }
struct Goal { id: GoalId, aspiration: LifeAspirationId, title: Title, target: NaiveDate, status: GoalStatus }
enum ProjectStatus { Planned, Active, OnHold, Completed, Dropped }
struct Project { id: ProjectId, goal: GoalId, title: Title, target: NaiveDate, status: ProjectStatus }

struct AspirationDashboard { aspiration: LifeAspiration, goals: Vec<(Goal, Vec<Project>)>,
                             needs_active_goal: bool }   // true when Active and no Goal is Active
```

The Goal and Project status values are a LifeOS decision. The transcripts do not list them. Allowed Goal changes: NotStarted to Active or Dropped, Active to Completed or Dropped, Completed or Dropped back to Active. Allowed Project changes: Planned to Active, OnHold, or Dropped, Active to OnHold, Completed, or Dropped, OnHold to Active or Dropped, Completed or Dropped back to Active. A change to the current status succeeds and changes nothing.

Each aggregate root (`Action`, `LifeAspiration`, `Goal`, `Project`) has one repository trait in `domain` and one sqlx implementation in `server`. Aggregates reference each other by id. Domain events wait until a consumer needs one. Phase 4's weekly roll-ups are the first likely consumer. The gRPC handlers parse proto messages into domain types once, then call application services that load an aggregate, call one method, and save it.

## Pull requests in landing order

| PR | Change | Depends on | Review-gated |
| --- | --- | --- | --- |
| P0.1 | Workspace, Docker Postgres, migrations runner, `GLOSSARY.md` | none | no |
| P0.2 | Proto crate, server with `SystemService.Ping` | P0.1 | no |
| P0.3 | Client shell, gRPC worker, e2e rig, `connected` scenario | P0.2 | yes |
| P1.1 | `Action` aggregate and `FocusView` logic in `domain` | P0.1 | no |
| P1.2 | `actions` table, `FocusService.CreateAction` and `ListFocus` | P0.2, P1.1 | no |
| P1.3 | Focus Zone UI to create and list Actions | P0.3, P1.2 | yes |
| P1.4 | Reschedule an Action, with backlog and future labels | P1.3 | yes |
| P1.5 | Complete and reopen an Action. Full `focus_zone` scenario. | P1.4 | yes |
| P2.1 | `LifeAspiration`, `Goal`, and `Project` aggregates in `domain` | P0.1 | no |
| P2.2 | Tables and `AlignmentService` | P0.2, P2.1 | no |
| P2.3 | Life Aspiration dashboard UI. Full `aspiration_dashboard` scenario. | P1.5, P2.2 | yes |

Dependency graph:

```
P0.1 ─┬─ P0.2 ─┬─ P0.3 ─────────────┐
      │        ├─ P1.2 ─ P1.3 ─ P1.4 ─ P1.5 ─┐
      ├─ P1.1 ─┘                              ├─ P2.3
      └─ P2.1 ─ P2.2 (also needs P0.2) ───────┘
```

P1.1 and P2.1 touch only `crates/domain` in separate modules, so either can land while the P0 chain is in progress. Every other PR waits for the PRs listed in its row.

Each PR is one branch from `main` and one GitHub pull request on `JayminPatel007/lifeos`. A pull request merges into `main` after its boxes are checked. A review-gated pull request also waits for you to approve its screenshots on GitHub.

## Phase 0: workspace and test rig

### P0.1 Workspace, Docker Postgres, and migrations

- [x] Depends on: nothing.
- [x] Files: `Cargo.toml`, `compose.yaml`, `crates/*/Cargo.toml` with empty `lib.rs` or `main.rs`, `crates/server/migrations/0001_init.sql`, `GLOSSARY.md`, `.gitignore`, `rust-toolchain.toml`.
- [x] Change: a workspace that builds. `docker compose up -d --wait` starts `postgres:17` with a healthcheck. `server migrate` applies the migrations with `sqlx::migrate!`.
- [x] Result you see: `cargo build --workspace` succeeds. Running `server migrate` twice prints the applied version and changes nothing the second time.
- [x] Unit: `cargo test --workspace` passes, with no tests yet.
- [x] Live: `docker compose up -d --wait && cargo run -p server -- migrate && cargo run -p server -- migrate` exits 0 both times. `psql -c '\dt'` lists `_sqlx_migrations`.
- [x] Perf: n/a. No runtime path exists yet.

### P0.2 Proto crate and server Ping

- [x] Depends on: P0.1.
- [x] Files: `proto/lifeos/v1/system.proto`, `crates/proto/{build.rs,src/lib.rs}`, `crates/server/src/{main.rs,config.rs,grpc.rs,grpc/system.rs}`, `crates/server/tests/ping.rs`.
- [x] Change: `crates/proto/build.rs` compiles the protos with `protox` and `tonic-prost-build`. `server serve --addr <addr>` runs migrations, then serves `SystemService.Ping`, which returns the server version and whether Postgres answers `SELECT 1`. The config comes from `DATABASE_URL` and `--addr`, and the server parses both at startup.
- [x] Result you see: `server serve` logs `listening on 127.0.0.1:50051`.
- [x] Unit: none. The server has no logic yet.
- [x] Live: `crates/server/tests/ping.rs` starts the server binary on a free port against the Docker database and calls `Ping` with a tonic client. Pass: `db_ok == true`.
- [x] Perf: n/a. Ping is not on a user path.

### P0.3 Client shell and the e2e rig

- [x] Depends on: P0.2.
- [x] Files: `crates/client/src/{lib.rs,main.rs,app.rs,worker.rs,clock.rs}`, `crates/e2e/{Cargo.toml,src/lib.rs,tests/connected.rs}`, `scripts/e2e.sh`.
- [x] Change, client: `client::App` shows a status line, **Connected to server vX** or **Server unreachable**. `App::new` takes the server address and a `Clock`. `main.rs` passes `SystemClock`. A test passes `FixedClock`.
- [x] Change, rig: `crates/e2e/src/lib.rs` exposes a `Stack` type. `Stack::start()` waits for Docker Postgres and creates a fresh database named `lifeos_e2e_<uuid>`. It starts the `server` binary on a free port and returns the address. `Drop` kills the server and drops the database. It also exposes `shot(harness, scenario, name)`, which writes `artifacts/e2e/<scenario>/<nn>-<name>.png`.
- [x] Change, script: `scripts/e2e.sh <scenario>` runs `docker compose up -d --wait`, builds the server, runs `cargo test -p e2e --test <scenario>`, and prints the screenshot paths.
- [x] Result you see: `01-connected.png` shows the status line **Connected to server**.
- [x] Unit: none.
- [x] Live: `scripts/e2e.sh connected` passes. A second case stops the server and expects **Server unreachable** within 2 seconds. Running the scenario twice in a row passes both times, because each run uses a fresh database.
- [x] Perf: n/a.
- [x] Review: you see both screenshots before merge.

## Phase 1: Focus Zone (slice 1)

The Focus Zone is the first screen. It shows today's open Actions, any backlog, and a **Completed today** list. You add an Action with a title and a priority. Its Do Date defaults to today. You push an Action to tomorrow or to a date you type. You check an Action to complete it.

### P1.1 Action aggregate and Focus Zone logic

- [x] Depends on: P0.1.
- [x] Files: `crates/domain/src/{lib.rs,ids.rs,title.rs,action.rs,focus.rs}`.
- [x] Change: the `Action`, `Priority`, `ActionState`, `Timing`, and `FocusView` types from the data shape. `FocusView::build(actions, today)` filters and sorts.
- [x] Result you see: the domain tests pass.
- [x] Unit: `cargo test -p domain` covers these cases:
  - A title made only of spaces fails to parse, and a 201-character title fails.
  - A Do Date one day before `today` is `Backlog`. A Do Date equal to `today` is `Today`. A later one is `Future`.
  - `FocusView` leaves out future Actions. It includes backlog Actions, sorted Urgent before P1 and an older Do Date before a newer one at the same priority.
  - Rescheduling a Done Action returns `ActionError::AlreadyDone`.
  - Completing twice keeps the first `completed_on`.
  - A Done Action appears in `completed_today` only when `completed_on == today`.
- [x] Live: n/a. This PR has no runtime entry point. P1.3 covers it live.
- [x] Perf: n/a. Pure functions over an in-memory list. P1.2 measures the query.

### P1.2 Actions table and FocusService

- [x] Depends on: P0.2, P1.1.
- [x] Files: `crates/server/migrations/0002_actions.sql`, `proto/lifeos/v1/focus.proto`, `crates/server/src/{app/focus.rs,db/actions.rs,grpc/focus.rs}`, `crates/server/tests/focus.rs`.
- [x] Change: `CreateAction(id, title, do_date, priority)` and `ListFocus(today)`. A create with an existing id and the same fields returns the stored Action. A create with an existing id and different fields returns `ALREADY_EXISTS`. A bad title returns `INVALID_ARGUMENT` with the field name.
- [x] Result you see: the integration tests pass against the Docker database.
- [x] Unit: covered by P1.1.
- [x] Live: `crates/server/tests/focus.rs` starts the server binary and works only through the gRPC client. Pass conditions:
  - It creates Actions dated yesterday, today, and tomorrow. `ListFocus(today)` returns yesterday's Action as backlog first, then today's, and leaves out tomorrow's.
  - Sending the same create twice stores one row.
  - After a server restart, `ListFocus` returns the same Actions.
- [x] Perf: the metric is server-side `ListFocus` latency, p95 over 200 calls, with 1,000 Actions seeded through `CreateAction`. The probe is `cargo test -p server --release --test focus_perf -- --nocapture`. This PR measures the first baseline, because no trunk baseline exists. It fails if p95 is over 50 ms. First baseline on 2026-12-19: p95 1.5 to 3.2 ms over 6 runs, 520 of 1,000 Actions returned.

### P1.3 Focus Zone UI to create and list Actions

- [x] Depends on: P0.3, P1.2.
- [x] Files: `crates/client/src/{app.rs,worker.rs,focus_zone.rs}`, `crates/e2e/tests/focus_zone.rs`.
- [x] Change: the Focus Zone screen.
  - It has a **New Action** text field, a **Priority** dropdown that defaults to P2, and an **Add** button. Pressing Enter in the field also adds.
  - Rows show a priority chip, the title, and a backlog marker when the Do Date is before today. The checkbox arrives with completing in P1.5.
  - While a request is in flight, the row shows as pending. A failed request shows the server's message under the field and keeps the typed text.
- [x] Result you see: you add three Actions, and they appear sorted by priority.
- [x] Unit: `FocusView` sorting is covered by P1.1. The client keeps no logic of its own beyond view state.
- [x] Live: `scripts/e2e.sh focus_zone`, the part `create`, with `FixedClock` at 2027-01-11. Pass conditions:
  - Type "Draft LifeOS plan" with P1 and click **Add**. Type "Buy coffee" with Quick and click **Add**. Type "Call bank" with Urgent and click **Add**.
  - The rows read, top to bottom, "Call bank", "Draft LifeOS plan", and "Buy coffee".
  - Typing only spaces and clicking **Add** shows "Title is required" and adds nothing.
  - Screenshots `01-empty.png`, `02-three-actions.png`, and `03-title-error.png`.
- [x] Perf: the metric is the Focus Zone frame time with 200 open Actions, measured as the median `harness.step()` time over 100 frames. The probe is in the e2e test, printed. This PR measures the first baseline. It fails if the median is over 8 ms, which is half of a 60 Hz frame. First baseline on 2026-12-19: median 64 microseconds, because the list lays out only the 11 visible rows.
- [x] Review: you see the three screenshots before merge.

### P1.4 Reschedule an Action

- [x] Depends on: P1.3.
- [x] Files: `proto/lifeos/v1/focus.proto`, `crates/server/src/{app/focus.rs,db/actions.rs,grpc/focus.rs}`, `crates/server/tests/focus.rs`, `crates/client/src/focus_zone.rs`, `crates/e2e/tests/focus_zone.rs`.
- [x] Change: `RescheduleAction(id, to)`. Each row gets a **Tomorrow** button and a **Move to** date field in `YYYY-MM-DD` format. A rescheduled Action leaves today's list until its date arrives.
- [x] Result you see: "Buy coffee" moves to tomorrow and disappears. An Action seeded for yesterday shows as backlog until you move it.
- [x] Unit: P1.1 covers rescheduling a Done Action. Add a test that rescheduling to the same date changes nothing.
- [x] Live: in `scripts/e2e.sh focus_zone`, the part `schedule`. Pass conditions:
  - Click **Tomorrow** on "Buy coffee". It leaves the list.
  - Move the `FixedClock` to 2027-01-12 and rebuild the `App` against the same server. "Buy coffee" is back as `Today`.
  - An Action created with Do Date 2027-01-10 shows the backlog marker. After **Move to** 2027-01-11, the marker is gone.
  - Typing "2027-13-40" in **Move to** shows "Not a date" and changes nothing.
  - Screenshots `04-backlog.png`, `05-moved-tomorrow.png`, `06-next-day.png`, and `07-date-error.png`.
- [x] Perf: re-run both P1.2 and P1.3 probes. Each fails if it is more than 20% over its baseline. Measured on 2026-12-19: ListFocus p95 1.2 to 1.6 ms, frame median 72 to 75 microseconds (+13 to 17%) after painting the row buttons by hand.
- [x] Review: you see the screenshots before merge.

### P1.5 Complete and reopen an Action

- [x] Depends on: P1.4.
- [x] Files: `proto/lifeos/v1/focus.proto`, `crates/server/src/{app/focus.rs,db/actions.rs,grpc/focus.rs}`, `crates/server/tests/focus.rs`, `crates/client/src/focus_zone.rs`, `crates/e2e/tests/focus_zone.rs`.
- [x] Change: `CompleteAction(id, on)` and `ReopenAction(id)`. Checking a row moves the Action into **Completed today**. Unchecking it there moves it back.
- [x] Result you see: the whole slice 1 loop works. You add Actions, push one, complete one, and they all survive a restart.
- [x] Unit: P1.1 covers completing twice. Add a test that reopening an Open Action changes nothing.
- [x] Live: the full `scripts/e2e.sh focus_zone` scenario runs the `create`, `schedule`, and `complete` parts in one run. Pass conditions:
  - Check "Call bank". It appears under **Completed today**, and the open list has two rows.
  - Sending `CompleteAction` twice through the gRPC client stores one completion.
  - Restart the server process and rebuild the `App`. The open list and **Completed today** match the screenshot from before the restart.
  - Screenshots `08-completed.png` and `09-after-restart.png`.
- [x] Perf: re-run the P1.2 and P1.3 probes against the same budgets. Measured on 2026-12-19: ListFocus p95 1.7 to 3.1 ms, frame median 66.5 microseconds after the row moved to one layout and a painted title.
- [x] Review: you see all nine `focus_zone` screenshots. Slice 1 is done when you approve them.

## Phase 2: Life Aspiration dashboard (slice 2)

The Alignment Zone lists your Life Aspirations. Opening one shows its dashboard, which lists the aspiration's Goals and each Goal's Projects. You add Goals and Projects from that dashboard. An Active aspiration without an Active Goal shows a prompt, because PPV Pro says each active aspiration needs one.

### P2.1 LifeAspiration, Goal, and Project aggregates

- [x] Depends on: P0.1.
- [x] Files: `crates/domain/src/{aspiration.rs,goal.rs,project.rs,alignment.rs}`.
- [x] Change: the types from the data shape. `AspirationDashboard::build(aspiration, goals, projects)` groups Projects under their Goal and sets `needs_active_goal`.
- [x] Result you see: the domain tests pass.
- [x] Unit: `cargo test -p domain` covers these cases:
  - Goal and Project status changes follow only the allowed transitions. A Completed Goal cannot become NotStarted.
  - `needs_active_goal` is true for an Active aspiration with only NotStarted Goals. It is false for an Inactive aspiration.
  - Projects are grouped under the right Goal, and Goals are ordered by target date.
- [x] Live: n/a. P2.3 covers it.
- [x] Perf: n/a. Pure functions.

### P2.2 Tables and AlignmentService

- [x] Depends on: P0.2, P2.1.
- [x] Files: `crates/server/migrations/0003_alignment.sql`, `proto/lifeos/v1/alignment.proto`, `crates/server/src/{app/alignment.rs,db/alignment.rs,grpc/alignment.rs}`, `crates/server/tests/alignment.rs`.
- [x] Change: `CreateAspiration`, `CreateGoal`, `CreateProject`, `SetGoalStatus`, `ListAspirations`, and `GetAspirationDashboard`. No `SetProjectStatus` yet, because no scenario needs it. The create calls are idempotent on their client-generated ids, the same way as `CreateAction`. Foreign keys reject a Goal whose aspiration does not exist.
- [x] Result you see: the integration tests pass.
- [x] Unit: covered by P2.1.
- [x] Live: `crates/server/tests/alignment.rs` starts the server binary and works only through the gRPC client. Pass conditions:
  - It creates one aspiration with two Goals, and gives one Goal two Projects. `GetAspirationDashboard` returns that tree.
  - A Goal for an unknown aspiration returns `NOT_FOUND`.
  - The tree survives a server restart.
- [x] Perf: the metric is server-side `GetAspirationDashboard` latency, p95 over 200 calls, for an aspiration with 20 Goals and 100 Projects. This PR measures the first baseline. It fails if p95 is over 50 ms. First baseline on 2026-12-19: p95 2.0 to 2.1 ms over 4 runs. Three sequential database round trips set the floor of 1.6 ms.

### P2.3 Life Aspiration dashboard UI

- [x] Depends on: P1.5, P2.2.
- [x] Files: `crates/client/src/{app.rs,worker.rs,nav.rs,alignment_zone.rs,aspiration_dashboard.rs}`, `crates/e2e/tests/aspiration_dashboard.rs`.
- [x] Change, navigation: a top bar with **Focus Zone** and **Alignment Zone**.
- [x] Change, Alignment Zone: it lists aspirations, with **New aspiration** for adding one.
- [x] Change, aspiration dashboard:
  - It shows the title, the "why" text, and Active or Inactive.
  - Each Goal is a section with its target date and status. The Goal's Projects are listed inside its section.
  - **Add goal** and **Add project** forms each take a title and a target date.
  - The prompt "This aspiration has no active goal" appears when `needs_active_goal` is true.
- [x] Result you see: you build the aspiration "Health that lasts", with a Goal and two Projects, through the UI only.
- [x] Unit: covered by P2.1.
- [x] Live: `scripts/e2e.sh aspiration_dashboard`. Pass conditions:
  - Create "Health that lasts". The no-active-goal prompt shows.
  - Add the Goal "Run a 10K" with target 2027-06-30 and set it to Active. The prompt disappears.
  - Add the Projects "Couch-to-10K plan" and "Buy running shoes" under "Run a 10K".
  - Switch to **Focus Zone** and back. The tree is unchanged.
  - Restart the server and rebuild the `App`. The tree is unchanged.
  - Screenshots `01-alignment-empty.png`, `02-aspiration-no-goal.png`, `03-goal-active.png`, `04-projects.png`, and `05-after-restart.png`.
- [x] Perf: the metric is dashboard frame time, the median `harness.step()` over 100 frames, with 20 Goals and 100 Projects. It fails if the median is over 8 ms. Also re-run the Focus Zone probes. Measured on 2026-12-19: dashboard median 382 to 385 microseconds with all 120 rows laid out, Focus Zone median 66 microseconds.
- [x] Review: you see all five screenshots. Slice 2 is done when you approve them.

## Phase 3: Actions in the hierarchy (slice 3)

Slice 3 connects daily work to direction. The Alignment Zone shows your Pillars and Purpose at the top. An Action can belong to a Project or a Routine, and the Focus Zone shows which one. A Goal holds Routines beside its Projects, and **Add today** turns a Routine into today's Action.

The slice is done when `scripts/e2e.sh hierarchy` passes and you approve its screenshots. The `focus_zone` and `aspiration_dashboard` scenarios must keep passing.

### Decisions for phase 3

These are LifeOS decisions. Bradley's public videos do not settle them. Each one waits for your review of this plan.

| Topic | Decision | Reason |
| --- | --- | --- |
| Pillars | One `PillarsAndPurpose` aggregate for the whole app. It holds a Purpose text and 0 to 6 Pillars. Each Pillar is 1 to 60 characters, and no two match when case is ignored. Fewer than 2 Pillars shows a hint, not an error. | Bradley says "two to six pillars". An empty list must be allowed so a new install can start. |
| Saving Pillars | You edit Purpose and Pillars together and save the whole set. The save carries the version it read, and a stale save gets `ABORTED`. | One form, one write. A stale save must not silently undo another edit. |
| What an Action belongs to | `ActionLink` is `None`, `Project(ProjectId)`, or `Routine(RoutineId)`. An Action belongs to at most one of them. | Bradley: Actions link to a Project, a Routine, or a Topic. Topics wait for phase 5. |
| Changing the link | You set the link when you create an Action, and you can change it later with **Link**. | Planning often starts with a loose Action. |
| Routine | A `Routine` has a title, a Goal, and Active or Paused. It has no schedule in phase 3. You press **Add today** to make today's Action. | A schedule engine is a large feature. Bradley's own flow is "add an action from the routine, it defaults to today". |
| One Action per Routine per day | **Add today** twice on the same day returns the same Action. A unique key on the Routine and the Do Date enforces it. | A double click or a retry must not create two Actions. |
| Project health | An Active Project shows its count of open Actions. An Active Project with no open Actions shows "No next Action". | From PPV classic: a project with no action items "is stalled". It is a hint and blocks nothing. |

### Data shape for slice 3

```rust
// crates/domain
struct PillarText(String);                       // trimmed, 1 to 60 characters
struct PillarsAndPurpose { purpose: String, pillars: Vec<PillarText>, version: i64 }
impl PillarsAndPurpose {
	fn replace(&mut self, purpose: &str, pillars: Vec<PillarText>) -> Result<(), PillarsError> // TooMany, Duplicate
	fn needs_more_pillars(&self) -> bool       // fewer than 2
}

id!(RoutineId);
enum ActionLink { None, Project(ProjectId), Routine(RoutineId) }
// Action gains `link: ActionLink`, set by `Action::create` and changed by `Action::link_to(ActionLink)`.

enum RoutineStatus { Active, Paused }
struct Routine { id: RoutineId, goal: GoalId, title: Title, status: RoutineStatus }
impl Routine { fn action_for(&self, id: ActionId, today: NaiveDate, priority: Priority) -> Result<Action, RoutineError> } // Paused fails

// AspirationDashboard gains Routines per Goal, and an open-Action count per Project.
struct GoalSection { goal: Goal, projects: Vec<(Project, ProjectHealth)>, routines: Vec<Routine> }
enum ProjectHealth { NotActive, OpenActions(u32), NoNextAction }
```

The Focus Zone and the dashboard need the title of an Action's Project or Routine. The server reads it with a join and returns it next to the Action. The domain `Action` keeps only the id.

### Pull requests in landing order

| PR | Change | Depends on | Review-gated |
| --- | --- | --- | --- |
| P3.1 | `PillarsAndPurpose` in domain, table, and `AlignmentService.GetPillars` and `SetPillars` | main | no |
| P3.2 | Pillars and Purpose at the top of the Alignment Zone, with an edit form | P3.1 | yes |
| P3.3 | `ActionLink` in domain, `actions.project_id`, the link in `CreateAction`, `LinkAction`, and project titles in `ListFocus` | main | no |
| P3.4 | Project picker on the Focus Zone form, project name on rows, open-Action counts on the dashboard | P3.2, P3.3 | yes |
| P3.5 | `Routine` in domain, `routines` table, `CreateRoutine`, `SetRoutineStatus`, `AddRoutineToday`, Routines in the dashboard response | P3.3 | no |
| P3.6 | Routines on the dashboard with **Add routine** and **Add today**, routine name on Focus Zone rows, full `hierarchy` scenario | P3.4, P3.5 | yes |

P3.1 and P3.3 are independent and can be built at the same time. P3.5 needs P3.3, because it adds the `Routine` case to `ActionLink`.

### P3.1 Pillars and Purpose on the server

- [x] Depends on: main.
- [x] Files: `crates/domain/src/pillars.rs`, `crates/domain/tests/pillars.rs`, `crates/domain/src/repository.rs`, `crates/server/migrations/0004_pillars.sql`, `proto/lifeos/v1/alignment.proto`, `crates/server/src/{app,db,grpc}/alignment.rs`, `crates/server/tests/pillars.rs`.
- [x] Change: the aggregate from the data shape, one row in `pillars_and_purpose`, `GetPillars`, and `SetPillars(purpose, pillars, expected_version)`.
- [x] Unit: 7 Pillars fail with `TooMany`. "Health" and " health " together fail with `Duplicate`. A 61-character Pillar fails. An empty Purpose is allowed. `needs_more_pillars` is true for 0 and 1 Pillars and false for 2.
- [x] Live: `crates/server/tests/pillars.rs` uses the real binary and the gRPC client only. A new database returns an empty set at version 0. A save at version 0 succeeds and returns version 1. A second save at version 0 gets `ABORTED`, and the stored set is unchanged. Repeating the same save at the current version succeeds and changes nothing. The set survives a server restart.
- [x] Perf: n/a. One small row.

### P3.2 Pillars and Purpose in the Alignment Zone

- [x] Depends on: P3.1.
- [x] Files: `crates/client/src/{alignment_zone.rs,pillars.rs,worker.rs}`, `crates/e2e/tests/hierarchy.rs`, `crates/e2e/src/lib.rs`.
- [x] Change: the top of the Alignment Zone shows the Purpose and the Pillars as pills. **Edit** opens a form with the Purpose field, one field per Pillar, **Add pillar** (hidden at 6), a remove button per Pillar, **Save**, and **Cancel**. Fewer than 2 Pillars shows "PPV Pro suggests two to six Pillars." A stale save shows "Someone else changed these. Reload to see them." and keeps your edits.
- [x] Live: `scripts/e2e.sh hierarchy`, the part `pillars`. Pass conditions:
  - A new install shows the empty state and the hint. Screenshot `01-pillars-empty.png`.
  - Enter the Purpose "Live well and help others grow" and the Pillars "Health", "Craft", and "Family", then save. The pills show in that order. Screenshot `02-pillars-saved.png`.
  - A second Pillar "health" shows "Already a Pillar" and saves nothing. Screenshot `03-pillar-duplicate.png`.
  - Rebuild the App. The Purpose and Pillars are unchanged.
- [x] Perf: n/a. The section adds at most 7 widgets.
- [x] Review: you see the three screenshots before merge.

### P3.3 Link an Action to a Project on the server

- [x] Depends on: main.
- [x] Files: `crates/domain/src/{action.rs,focus.rs}`, `crates/domain/tests/action.rs`, `crates/server/migrations/0005_action_links.sql`, `proto/lifeos/v1/focus.proto`, `crates/server/src/{app,db,grpc}/focus.rs`, `crates/server/tests/focus.rs`.
- [x] Change: `Action` gains `link: ActionLink`, with only the `None` and `Project` cases until P3.5. `actions.project_id` is a nullable foreign key. `CreateAction` takes an optional `project_id`. `LinkAction(id, project_id)` sets or clears the link and goes through the existing compare-and-set loop. `ListFocus` returns the project title next to each linked Action.
- [x] Unit: `link_to` works on an open Action and on a done Action. `matches_creation` compares the link.
- [x] Live: in `crates/server/tests/focus.rs`, through gRPC only:
  - A create with an unknown `project_id` gets `NOT_FOUND`.
  - A linked Action lists with its project title.
  - `LinkAction` to none clears the title.
  - A retried create with a different `project_id` gets `ALREADY_EXISTS`.
- [x] Perf: re-run the ListFocus probe with half of the 1,000 Actions linked. It fails if p95 is more than 20% over the 1.2 to 3.2 ms band.

### P3.4 Projects in the Focus Zone and the dashboard

- [x] Depends on: P3.2, P3.3.
- [x] Files: `proto/lifeos/v1/alignment.proto`, `crates/server/src/{app,db,grpc}/alignment.rs`, `crates/server/tests/alignment.rs`, `crates/client/src/{focus_zone.rs,aspiration_dashboard.rs,worker.rs}`, `crates/e2e/tests/hierarchy.rs`.
- [x] Change, server: `GetAspirationDashboard` returns `ProjectHealth` for each Project. The domain computes it from the open-Action counts that the server reads.
- [x] Change, Focus Zone: the New Action form gains a **Project** menu that lists Active Projects by name, with "No project" first. Linked rows show the project name in weak text after the title. Each row's **Link** control sets or clears the Project.
- [x] Change, dashboard: each Active Project row shows "2 open Actions" or "No next Action".
- [x] Live: in `scripts/e2e.sh hierarchy`, the part `projects`. Pass conditions:
  - Seed the "Health that lasts" tree through `AlignmentApi`. Create the Action "Order running shoes" linked to "Buy running shoes" from the Focus Zone. The row shows the project name. Screenshot `04-action-with-project.png`.
  - In the dashboard, "Buy running shoes" shows "1 open Action" and "Couch-to-10K plan" shows "No next Action". Screenshot `05-project-health.png`.
  - Complete "Order running shoes" in the Focus Zone, then return. "Buy running shoes" shows "No next Action".
- [x] Perf: the Focus Zone frame probe with half of the rows linked. It fails over 76.8 microseconds, which is 20% over the 64 microsecond baseline. Measured on 2026-12-20: 78 to 79.5 microseconds against 66 on main in alternating runs, a miss of about 2% from one more button and the project name per visible row. Accepted when you merged #17. The Focus Zone baseline is now 78 microseconds, so its gate is 93.6. Re-run the dashboard frame probe and the GetAspirationDashboard probe against their P2 baselines plus 20%.
- [x] Review: you see the two screenshots before merge.

### P3.5 Routines on the server

- [x] Depends on: P3.3.
- [x] Files: `crates/domain/src/{routine.rs,action.rs,alignment.rs,ids.rs}`, `crates/domain/tests/routine.rs`, `crates/server/migrations/0006_routines.sql`, `proto/lifeos/v1/alignment.proto`, `proto/lifeos/v1/focus.proto`, `crates/server/src/{app,db,grpc}/{alignment,focus}.rs`, `crates/server/tests/routines.rs`.
- [x] Change: the `Routine` aggregate and the `routines` table. `actions` gains a nullable `routine_id` and a check that at most one of `project_id` and `routine_id` is set. It also gains a unique index on `(routine_id, do_date)`. The new calls are `CreateRoutine`, `SetRoutineStatus`, and `AddRoutineToday(routine_id, action_id, today, priority)`. `ListFocus` returns the routine title. The dashboard lists Routines under each Goal.
- [x] Unit: a Paused Routine refuses `action_for`. The Action from `action_for` is linked to its Routine and dated today.
- [x] Live: in `crates/server/tests/routines.rs`, through gRPC only:
  - `AddRoutineToday` twice on one day returns the same Action and stores one row, even with a new `action_id`.
  - The next day it creates a new Action.
  - A Paused Routine gets `FAILED_PRECONDITION`.
  - The Action lists in the Focus Zone with the routine title.
  - Routines survive a restart.
- [x] Perf: re-run the GetAspirationDashboard probe with 20 Routines added. It fails if p95 is more than 20% over 2.1 ms.

### P3.6 Routines in the UI and the full scenario

- [x] Depends on: P3.4, P3.5.
- [x] Files: `crates/client/src/{aspiration_dashboard.rs,focus_zone.rs,worker.rs}`, `crates/e2e/tests/hierarchy.rs`.
- [x] Change: each Project row gets status buttons from the domain's allowed transitions (Activate, Hold, Complete), like Goal rows, so a Project can become Active in the app.
- [x] Change: each Goal section lists its Routines below its Projects. Each Routine row has a status pill, **Add today**, and **Pause** or **Resume**. **Add routine** works like **Add project**. Focus Zone rows show the routine name like a project name. After **Add today**, the button reads "Added for today" until the date changes.
- [x] Live: the full `scripts/e2e.sh hierarchy` scenario runs `pillars`, `projects`, and `routines` in one test. The `routines` part passes these conditions:
  - Add the Routine "Morning run" to "Run a 10K". Screenshot `06-routine.png`.
  - Press **Add today**. The Focus Zone shows "Morning run" with the routine name. Screenshot `07-routine-action.png`.
  - Pressing **Add today** again through `FocusApi` stores no second Action.
  - Pause the Routine. **Add today** is hidden.
  - Restart the server and rebuild the App. The Pillars, the tree, and today's list are unchanged. Screenshot `08-after-restart.png`.
- [x] Perf: re-run the Focus Zone and dashboard frame probes against their gates.
- [x] Review: you see the three screenshots. Slice 3 is done when you approve them.

## Phase 4: Cycles (slice 4)

Slice 4 adds PPV Pro's review rhythm below the annual review. Each day has a daily entry that names what would make today a success and ends with a reflection. Each week has a weekly review that rolls up its days and checks the system. Each DuoCycle of eight weeks commits to one to three priorities. A new **Cycles** tab holds the weekly review and the current DuoCycle. The daily entry lives in the Focus Zone, because Bradley keeps "today's daily entry" there (`oPyeiiJyGA8`).

The slice is done when `scripts/e2e.sh cycles` passes and you approve its screenshots. The `focus_zone`, `aspiration_dashboard`, and `hierarchy` scenarios must keep passing.

### What Bradley's videos settle

- Daily entries roll up into weekly reviews, and eight weeks roll up into a DuoCycle. The annual review sits above (`oPyeiiJyGA8`).
- A DuoCycle commits to "one, two, three priorities", defined as "what would make this duo cycle a success". Daily planning asks the same question for today (`kuU5MhiRgGA`).
- DuoCycles replace monthly and quarterly reviews. "You no longer need the monthly cycle" (`kuU5MhiRgGA`).
- A weekly review takes 20 to 30 minutes and is a scheduled Action "at a consistent time in a consistent place every week" (`kuU5MhiRgGA`).
- A daily entry holds a morning startup, an end-of-day reflection, journaling, and tracking (`oPyeiiJyGA8`). The tracked fields are not public.

### Decisions for phase 4

These are LifeOS decisions. Bradley's public videos do not settle them.

| Topic | Decision | Reason |
| --- | --- | --- |
| Daily entry | One `DailyEntry` per date. It holds up to 3 **success Actions**, chosen from that day's Actions, and a free-text **reflection**. It exists once you set either. | "What would make today a success" with "one or two things, maybe three". Picking Actions ties the answer to real work. |
| Tracking | No tracked values in phase 4. | The tracked fields are not public, and inventing a schema now would be a guess. A later phase can add them. |
| Success Actions | You star an Action in the Focus Zone to add it. A fourth star is refused with "Three is the most for one day." A starred Action keeps its star when done. Moving it to another day removes the star. | One gesture where the work already is. A star on a moved Action would point at the wrong day. |
| Week | A week runs Monday to Sunday and is named by its Monday. | ISO weeks, the common default. |
| Weekly review | One `WeeklyReview` per week. It has a fixed checklist, notes, and a **Complete** button. Its roll-up is computed on read and never stored. | A stored roll-up goes stale when an Action changes later. |
| Weekly checklist | Five steps: reflect on your Pillars, check aspirations with no active Goal, check Projects with no next Action, review this DuoCycle's priorities, and plan next week. Each step can be checked off. The two "check" steps show their counts from the live data. | It follows the PPV loop: Pillars in every weekly review (`cmnh4DjJphs`), then aspirations, then Projects, then the cycle. |
| DuoCycle | Eight weeks that start on a Monday you pick. DuoCycles never overlap. One is current when today falls inside it. | Bradley's "eight weeks". Picking the start lets you line it up with your year. |
| DuoCycle priorities | 1 to 3 priorities, each a title with an optional Goal. Each can be marked achieved. You may edit them until the DuoCycle's second week begins, and after that they are locked. | A commitment that can be rewritten at any time is no commitment. One week gives time to settle. |
| Completing a weekly review | **Complete** keeps the notes and checklist read-only. **Reopen** unlocks them. Both are idempotent. | Same pattern as Actions. |
| Annual review | Not in phase 4. | It sits above DuoCycles and needs a year of data to be worth testing. |

### Data shape for slice 4

```rust
// crates/domain
struct WeekStart(NaiveDate);                     // always a Monday
impl WeekStart { fn of(day: NaiveDate) -> Self; fn days(&self) -> [NaiveDate; 7] }

struct DailyEntry { date: NaiveDate, success: Vec<ActionId>, reflection: String, version: i64 }
impl DailyEntry {
	fn star(&mut self, action: &Action) -> Result<(), DailyEntryError>   // TooMany, WrongDay
	fn unstar(&mut self, id: ActionId)
	fn reflect(&mut self, text: &str)
}

enum ReviewStep { Pillars, AspirationsWithoutGoal, StalledProjects, DuoCyclePriorities, PlanNextWeek }
struct WeeklyReview { week: WeekStart, done_steps: BTreeSet<ReviewStep>, notes: String, completed: bool, version: i64 }

struct WeekRollup {                                // computed, never stored
	days: [DayRollup; 7],                          // completed count, success starred and done, reflection
	aspirations_without_goal: u32,
	stalled_projects: u32,
	duo_cycle: Option<(DuoCycleId, u8)>,           // which cycle, week 1 to 8
}

id!(DuoCycleId);
struct DuoCycle { id: DuoCycleId, start: WeekStart, priorities: Vec<DuoPriority>, version: i64 }
struct DuoPriority { title: Title, goal: Option<GoalId>, achieved: bool }
impl DuoCycle {
	fn weeks(&self) -> [WeekStart; 8]
	fn set_priorities(&mut self, p: Vec<DuoPriority>, today: NaiveDate) -> Result<(), DuoCycleError> // Empty, TooMany, Locked
	fn mark_achieved(&mut self, index: usize, achieved: bool)
}
```

Saves of a daily entry, a weekly review, and a DuoCycle carry the version they read, like Pillars. A stale save gets `ABORTED`.

### Pull requests in landing order

| PR | Change | Depends on | Review-gated |
| --- | --- | --- | --- |
| P4.1 | `DailyEntry` and `WeekStart` in domain, table, `CycleService.GetDailyEntry` and `SaveDailyEntry`, and star clean-up when an Action moves | main | no |
| P4.2 | Daily entry in the Focus Zone: stars on rows, a "Today a success if…" strip, and an end-of-day reflection | P4.1 | yes |
| P4.3 | `DuoCycle` in domain, table, `CreateDuoCycle`, `SaveDuoCycle`, `CurrentDuoCycle` | main | no |
| P4.4 | `WeeklyReview` and `WeekRollup` in domain, table, `GetWeeklyReview` (review plus roll-up) and `SaveWeeklyReview` | P4.1, P4.3 | no |
| P4.5 | The **Cycles** tab: this week's review with its roll-up and checklist, the current DuoCycle with its priorities, week navigation, and the full `cycles` scenario | P4.2, P4.4 | yes |

P4.1 and P4.3 are independent and can be built at the same time.

### P4.1 Daily entries on the server

- [x] Depends on: main.
- [x] Files: `crates/domain/src/{cycles.rs,week.rs}`, `crates/domain/tests/daily_entry.rs`, `crates/server/migrations/0007_daily_entries.sql`, `proto/lifeos/v1/cycles.proto`, `crates/server/src/{app,db,grpc}/cycles.rs`, `crates/server/src/app/focus.rs`, `crates/server/tests/daily_entries.rs`.
- [x] Change: the `DailyEntry` aggregate, one row per date, and a new `CycleService` with `GetDailyEntry(date)` and `SaveDailyEntry(date, success_ids, reflection, expected_version)`. A date with no row reads as empty at version 0. `RescheduleAction` removes the moved Action's star in the same transaction.
- [x] Unit: a fourth star fails with `TooMany`. Starring an Action whose Do Date is another day fails with `WrongDay`. Starring twice keeps one star. `WeekStart::of` returns the Monday for each of the seven days.
- [x] Live: in `crates/server/tests/daily_entries.rs`, through gRPC only:
  - An empty day reads at version 0. Saving 2 stars and a reflection returns version 1.
  - A stale save gets `ABORTED`, and nothing changes.
  - A star on an unknown Action gets `NOT_FOUND`.
  - Rescheduling a starred Action to tomorrow removes its star.
  - The entry survives a restart.
- [x] Perf: n/a. One row per day.

### P4.2 The daily entry in the Focus Zone

- [x] Depends on: P4.1.
- [x] Files: `crates/client/src/{focus_zone.rs,daily_entry.rs,worker.rs}`, `crates/e2e/tests/cycles.rs`, `crates/e2e/src/lib.rs`.
- [x] Change: each of today's rows gets a star. Starred Actions show in a "Today a success if…" strip above the list. A fourth star shows "Three is the most for one day." Below the list, **End of day** opens the reflection field, which saves when you leave it or press **Save**.
- [x] Live: `scripts/e2e.sh cycles`, part `daily`. Pass conditions:
  - Create three Actions, star two, and see them in the strip in priority order. Screenshot `01-success-strip.png`.
  - A third star works, and a fourth shows the limit message and stores nothing.
  - Complete a starred Action. It stays in the strip, struck through.
  - Write the reflection "Good run, slow start." and rebuild the App. The strip and reflection are unchanged. Screenshot `02-reflection.png`.
- [x] Perf: the Focus Zone frame probe with 3 starred rows. Gate 93.6 microseconds.
- [x] Review: you see the two screenshots before merge.

### P4.3 DuoCycles on the server

- [x] Depends on: main.
- [x] Files: `crates/domain/src/duo_cycle.rs`, `crates/domain/tests/duo_cycle.rs`, `crates/server/migrations/0008_duo_cycles.sql`, `proto/lifeos/v1/cycles.proto`, `crates/server/src/{app,db,grpc}/cycles.rs`, `crates/server/tests/duo_cycles.rs`.
- [x] Change: the `DuoCycle` aggregate and table. `CreateDuoCycle(id, start)` refuses a start that is not a Monday or that overlaps another cycle. `SaveDuoCycle` carries the version. `CurrentDuoCycle(today)` returns the cycle that contains today and its week number, or none.
- [x] Unit: 0 and 4 priorities fail. Changing priorities on the first day of week 2 fails with `Locked`, and the last day of week 1 succeeds. `mark_achieved` works when locked. `weeks()` returns eight Mondays.
- [x] Live: in `crates/server/tests/duo_cycles.rs`, through gRPC only:
  - An overlapping start gets `FAILED_PRECONDITION`. A Tuesday start gets `INVALID_ARGUMENT`.
  - Repeating a create is idempotent.
  - `CurrentDuoCycle` on the start date returns week 1, and on the 56th day returns week 8. The day after returns none.
  - A stale save gets `ABORTED`. A save after week 1 that changes priorities gets `FAILED_PRECONDITION`.
- [x] Perf: n/a.

### P4.4 Weekly reviews on the server

- [x] Depends on: P4.1, P4.3.
- [x] Files: `crates/domain/src/weekly_review.rs`, `crates/domain/tests/weekly_review.rs`, `crates/server/migrations/0009_weekly_reviews.sql`, `proto/lifeos/v1/cycles.proto`, `crates/server/src/{app,db,grpc}/cycles.rs`, `crates/server/tests/weekly_reviews.rs`, `crates/server/tests/cycles_perf.rs`.
- [x] Change: the `WeeklyReview` aggregate and table. `GetWeeklyReview(week)` returns the review and its `WeekRollup`: per day, the count of completed Actions, the starred Actions and whether each is done, and the reflection. It also counts aspirations with no active Goal and Active Projects with no open Action, and gives the DuoCycle week. `SaveWeeklyReview` carries the version. A completed review refuses changes until reopened.
- [x] Unit: a completed review refuses a checklist change. Reopen then allows it. `WeekRollup` puts each completed Action on the day it was completed, not its Do Date.
- [x] Live: in `crates/server/tests/weekly_reviews.rs`, through gRPC only:
  - Seed a week: Actions completed on Monday and Wednesday, stars on Wednesday, a reflection on Friday, one Active aspiration with no active Goal, and one stalled Project. The roll-up matches each day and count exactly.
  - Completing an Action changes the next read of the roll-up.
  - Check off two steps and complete. A further change gets `FAILED_PRECONDITION`. Reopen and change succeed.
  - The review survives a restart.
- [x] Perf: in `cycles_perf.rs`, seed a year (365 daily entries, 3,000 Actions, 6 DuoCycles) and time `GetWeeklyReview`. p95 must be 10 ms or less. Explain the number against Ping.

### P4.5 The Cycles tab and the full scenario

- [x] Depends on: P4.2, P4.4.
- [x] Files: `crates/client/src/{cycles_zone.rs,nav.rs,app.rs,worker.rs}`, `crates/e2e/tests/cycles.rs`, `crates/e2e/tests/cycles_perf.rs`.
- [x] Change: a third tab, **Cycles**. It shows this week, named by its dates, with **‹** and **›** to move between weeks. Below are seven day rows with their completed counts, stars, and reflections. Then come the five checklist steps, with live counts on the two "check" steps, then the notes, then **Complete** or **Reopen**. A DuoCycle panel shows "Week 3 of 8", the priorities with achieved checkboxes, and **New DuoCycle** when none is current.
- [x] Live: the full `scripts/e2e.sh cycles` scenario runs `daily`, `duo`, and `weekly` in one test. The `duo` and `weekly` parts pass these conditions:
  - With no DuoCycle, the panel offers **New DuoCycle**. Create one starting this Monday with the priorities "Run a 10K under 60 minutes" (linked to the Goal "Run a 10K") and "Ship LifeOS phase 4". Screenshot `03-duo-cycle.png`.
  - Open this week's review. Monday shows the Actions completed in the `daily` part and its stars. Screenshot `04-weekly-rollup.png`.
  - Check off all five steps, write notes, and press **Complete**. The checklist locks. Screenshot `05-review-complete.png`.
  - Mark the first priority achieved.
  - Move back one week with **‹**. It shows an empty review. Move forward again.
  - Restart the server and rebuild the App. The review, the DuoCycle, and today's strip are unchanged. Screenshot `06-after-restart.png`.
- [x] Perf: the Cycles tab frame probe with a full week (7 days, 21 stars, reflections). Gate: median 500 microseconds or less. Re-run the Focus Zone probe. Measured on 2026-12-21: Cycles tab median 126.5 to 131 microseconds with a full week, Focus Zone 87.2 to 88.4.
- [x] Review: you see the four screenshots. Slice 4 is done when you approve them.

## Phase 5: Knowledge Zone (slice 5)

Slice 5 adds PPV Pro's third zone. A **Knowledge** tab holds Topics, NeuroBits, and People. A Topic page gathers everything linked to it, so knowledge resurfaces in context: "everything related to that topic is resurfacing and available for you then" (`oPyeiiJyGA8`). NeuroBits are one collection of media, notes, and documents, and media moves through plan, viewing, and completed. Each Person has a page with an interaction history.

The slice is done when `scripts/e2e.sh knowledge` passes and you approve its screenshots. The `focus_zone`, `hierarchy`, `aspiration_dashboard`, and `cycles` scenarios must keep passing.

### What Bradley's videos settle

- The Knowledge Zone holds "the topic vault ... the neurobits, people and remembrance" (`oPyeiiJyGA8`). Remembrance is phase 6.
- The Topic vault is the old Knowledge vault, renamed "for the sole purpose of it just being clearer". A topic page shows linked NeuroBits and "all the goals, all the clients, all the people, everything else that's relevant to that topic" (`oPyeiiJyGA8`).
- NeuroBits are one database, "organized into three different segments. Media, notes, and documents". Media is "media" whether a video, a podcast, a course, or a book. Notes are "typically from your own thinking". Documents are "external items that are useful as resources" (`oPyeiiJyGA8`).
- NeuroBits are also a pipeline for media: "plan viewing, what you are currently viewing ... and what you've completed" (`oPyeiiJyGA8`).
- A Person has a page with "your history of interactions with them" (`oPyeiiJyGA8`).
- Actions link to a Project, a Routine, or a Topic (`oPyeiiJyGA8`).

### Decisions for phase 5

These are LifeOS decisions. Bradley's public videos do not settle them.

| Topic | Decision | Reason |
| --- | --- | --- |
| Topic | A title of 1 to 60 characters, unique when case is ignored, and an optional description. Topics are flat, with no parent Topics. | Bradley's vault is a flat list. Nesting would be a guess. |
| What links to a Topic | Actions, Goals, NeuroBits, and People. Each holds 0 to 5 Topics. Projects reach a Topic through their Goal. | These are the four kinds Bradley names on a topic page. A cap keeps tagging deliberate. |
| Topic link versus ActionLink | Topics are a separate set beside an Action's Project or Routine link. An Action can have a Project and Topics. | Notion relations are independent. Making Topic a third exclusive `ActionLink` case would force a choice no user makes. |
| Storing links | One join table per kind (`action_topics`, `goal_topics`, `neurobit_topics`, `person_topics`), each with real foreign keys. | One table with a "kind" column cannot have foreign keys, so a link could point at nothing. |
| NeuroBit | A title, a kind (Media, Note, or Document), an optional URL, an optional body, and Topics. A Media NeuroBit also has a stage (Plan, Viewing, or Completed) and an optional rating of 1 to 5 once Completed. | The three segments and the media pipeline come from Bradley. The rating needs something to rate, so it waits for Completed. |
| Media stages | Plan to Viewing to Completed, and Completed back to Viewing to rewatch. Plan can also go straight to Completed. | A small state machine like Goal and Project statuses. |
| Person | A name of 1 to 80 characters, an optional note, and Topics. Names need not be unique. | Two people can share a name. |
| Interaction | Its own aggregate: a date, a short note, and the Person it belongs to by id. An interaction is added and can be edited, never deleted. | Interactions grow without limit. Keeping them out of the Person aggregate keeps each save small. |
| Topic page | Computed on read. It shows linked Goals with their status, open Actions, Actions completed in the last 30 days, NeuroBits grouped by kind, and People with their last interaction date. | Like the weekly roll-up, a stored page would go stale. |
| Where you set Topics | A **Topics…** menu on Focus Zone rows, Goal rows, NeuroBits, and People. | The same pattern as **Link…** in phase 3. |
| Search | No search in phase 5. Lists sort by title, and the NeuroBits list filters by kind and stage. | Search is its own feature. A few hundred items scroll fine. |

### Data shape for slice 5

```rust
// crates/domain
id!(TopicId); id!(NeuroBitId); id!(PersonId); id!(InteractionId);

struct TopicTitle(String);                    // trimmed, 1 to 60 characters
struct Topic { id: TopicId, title: TopicTitle, description: String }
struct TopicSet(BTreeSet<TopicId>);           // 0 to 5, checked when built

enum NeuroBitKind { Media(MediaState), Note, Document }
enum MediaState { Plan, Viewing, Completed { rating: Option<Rating> } }
struct Rating(u8);                            // 1 to 5
struct NeuroBit { id: NeuroBitId, title: Title, kind: NeuroBitKind, url: Option<Url>, body: String, topics: TopicSet }
impl NeuroBit { fn advance(&mut self, to: MediaStage) -> Result<(), NeuroBitError>; fn rate(&mut self, r: Rating) -> Result<(), NeuroBitError> }

struct Person { id: PersonId, name: PersonName, note: String, topics: TopicSet }
struct Interaction { id: InteractionId, person: PersonId, on: NaiveDate, note: String }

// Action and Goal each gain `topics: TopicSet`, changed by `set_topics`.

struct TopicPage {                            // computed, never stored
	topic: Topic,
	goals: Vec<Goal>,
	open_actions: Vec<Action>,
	recent_done: Vec<Action>,                 // completed in the last 30 days
	neurobits: Vec<NeuroBit>,                 // grouped by kind in the UI
	people: Vec<(Person, Option<NaiveDate>)>, // last interaction
}
```

### Pull requests in landing order

Every PR targets `main`. A PR that needs an unmerged one says which to merge first.

| PR | Change | Depends on | Review-gated |
| --- | --- | --- | --- |
| P5.1 | `Topic` and `TopicSet` in domain, the `topics` table, `action_topics` and `goal_topics`, `KnowledgeService.CreateTopic`, `UpdateTopic`, `ListTopics`, `SetActionTopics`, `SetGoalTopics`, and `GetTopicPage` with Goals and Actions | main | no |
| P5.2 | `NeuroBit` in domain, `neurobits` and `neurobit_topics`, `CreateNeuroBit`, `SaveNeuroBit`, `ListNeuroBits` with kind and stage filters, and NeuroBits on the topic page | P5.1 | no |
| P5.3 | `Person` and `Interaction` in domain, `people`, `person_topics`, and `interactions`, `CreatePerson`, `SavePerson`, `ListPeople`, `AddInteraction`, `EditInteraction`, `GetPerson` with its history, and People on the topic page | P5.1 | no |
| P5.4 | The **Knowledge** tab with Topics, the topic page, and NeuroBits with the media pipeline | P5.2 | yes |
| P5.5 | People and person pages in the Knowledge tab, **Topics…** on Focus Zone and Goal rows, and the full `knowledge` scenario | P5.3, P5.4 | yes |

P5.2 and P5.3 are independent and can be built at the same time.

### P5.1 Topics on the server

- [x] Depends on: main.
- [x] Files: `crates/domain/src/{topic.rs,action.rs,goal.rs}`, `crates/domain/tests/topic.rs`, `crates/server/migrations/0010_topics.sql`, `proto/lifeos/v1/knowledge.proto`, `crates/server/src/{app,db,grpc}/knowledge.rs`, `crates/server/tests/topics.rs`.
- [x] Change: the `Topic` aggregate and table, a new `KnowledgeService`, and Topic sets on Actions and Goals stored in `action_topics` and `goal_topics`. `GetTopicPage(topic, today)` returns the Topic, its Goals, its open Actions, and its Actions completed in the 30 days up to `today`.
- [x] Unit: a sixth Topic fails with `TooMany`. A 61-character title fails. "Running" and " running " are the same title for uniqueness. `set_topics` with the same set changes nothing.
- [x] Live: in `crates/server/tests/topics.rs`, through gRPC only:
  - A second Topic named "running" after "Running" gets `ALREADY_EXISTS`.
  - Repeating a create is idempotent.
  - Linking an unknown Topic gets `NOT_FOUND`.
  - The topic page lists a linked Goal, an open Action, and an Action completed 3 days ago, and leaves out one completed 40 days ago.
  - Unlinking removes them from the next read.
  - Links survive a restart.
- [x] Perf: n/a until P5.3 adds the last part of the page.

### P5.2 NeuroBits on the server

- [x] Depends on: P5.1.
- [x] Files: `crates/domain/src/neurobit.rs`, `crates/domain/tests/neurobit.rs`, `crates/server/migrations/0011_neurobits.sql`, `proto/lifeos/v1/knowledge.proto`, `crates/server/src/{app,db,grpc}/neurobits.rs`, `crates/server/tests/neurobits.rs`.
- [x] Change: the `NeuroBit` aggregate and table, `neurobit_topics`, `CreateNeuroBit`, `SaveNeuroBit` with a version, and `ListNeuroBits(kind, stage)` sorted by title. The topic page gains NeuroBits.
- [x] Unit: Plan to Viewing to Completed works, and Completed back to Viewing works. Viewing back to Plan fails. Rating a Note fails. Rating Media that is not Completed fails. Rating 0 and 6 fail. A URL that does not parse fails.
- [x] Live: in `crates/server/tests/neurobits.rs`, through gRPC only:
  - Create one of each kind. The kind filter returns only that kind, and the stage filter returns only Media at that stage.
  - A stale save gets `ABORTED`.
  - A NeuroBit linked to a Topic shows on its page.
  - NeuroBits survive a restart.
- [x] Perf: n/a.

### P5.3 People on the server

- [x] Depends on: P5.1.
- [x] Files: `crates/domain/src/{person.rs,interaction.rs}`, `crates/domain/tests/person.rs`, `crates/server/migrations/0012_people.sql`, `proto/lifeos/v1/knowledge.proto`, `crates/server/src/{app,db,grpc}/people.rs`, `crates/server/tests/people.rs`, `crates/server/tests/knowledge_perf.rs`.
- [x] Change: the `Person` and `Interaction` aggregates and tables, and `person_topics`. The new calls are `CreatePerson`, `SavePerson` with a version, and `ListPeople` sorted by name with each person's last interaction date. They also include `AddInteraction`, which is idempotent by id, `EditInteraction`, and `GetPerson` with interactions newest first. The topic page gains People with their last interaction date.
- [x] Unit: an empty name fails. An 81-character name fails. An interaction note may be empty, but an interaction needs a date.
- [x] Live: in `crates/server/tests/people.rs`, through gRPC only:
  - Two people named "Sam" both store.
  - Three interactions list newest first, and `ListPeople` shows the newest date.
  - Repeating `AddInteraction` stores one row.
  - An interaction for an unknown Person gets `NOT_FOUND`.
  - People survive a restart.
- [x] Perf: in `knowledge_perf.rs`, seed 50 Topics, 2,000 Actions, 500 NeuroBits, 200 People, and 2,000 interactions, then time `GetTopicPage` for a busy Topic. p95 must be 5 ms or less. Explain the number against Ping.

### P5.4 The Knowledge tab with Topics and NeuroBits

- [x] Depends on: P5.2.
- [x] Files: `crates/client/src/{knowledge_zone.rs,topic_page.rs,neurobits.rs,nav.rs,app.rs,worker.rs}`, `crates/e2e/tests/knowledge.rs`, `crates/e2e/src/lib.rs`, `crates/e2e/tests/knowledge_perf.rs`.
- [x] Change: a fourth tab, **Knowledge**, with three sections: **Topics**, **NeuroBits**, and **People** (People is filled in P5.5).
  - **Topics** lists Topics with their link counts and has **New topic**.
  - A topic page shows its description and then Goals, open Actions, recently done Actions, and NeuroBits grouped as Media, Notes, and Documents.
  - **NeuroBits** shows a kind filter and a media pipeline of three columns (Plan, Viewing, Completed) with a move control on each card, or a plain list for Notes and Documents. **New NeuroBit** opens a form with the kind, title, URL or body, and Topics.
  - A Completed card shows its rating as five stars that you can click.
- [x] Live: `scripts/e2e.sh knowledge`, parts `topics` and `neurobits`. Pass conditions:
  - Create the Topic "Running" with a description. Screenshot `01-topics.png`.
  - Add the Media NeuroBit "Born to Run" (a book) and the Note "Cadence drills" to "Running". Move "Born to Run" from Plan to Viewing to Completed, and rate it 4. Screenshot `02-media-pipeline.png`.
  - Open the topic page. It lists both NeuroBits under their kinds. Screenshot `03-topic-page.png`.
  - Rebuild the App. The Topic, the NeuroBits, the stage, and the rating are unchanged.
- [x] Perf: the Knowledge tab frame probe on a topic page with 20 Goals, 50 Actions, and 60 NeuroBits. Gate: median 500 microseconds or less.
- [x] Review: you see the three screenshots before merge.

### P5.5 People, Topics on rows, and the full scenario

- [x] Depends on: P5.3, P5.4.
- [x] Files: `crates/client/src/{knowledge_zone.rs,people.rs,topic_page.rs,focus_zone.rs,aspiration_dashboard.rs,worker.rs}`, `crates/e2e/tests/knowledge.rs`.
- [x] Change:
  - **People** lists people by name with their last interaction. A person page shows the note, Topics, and the interaction history newest first, with **Add interaction** (date defaulting to today, and a note).
  - **Topics…** on Focus Zone rows and Goal rows sets an item's Topics. Rows with Topics show them as small chips.
  - The topic page gains People.
- [x] Live: the full `scripts/e2e.sh knowledge` scenario runs `topics`, `neurobits`, and `people` in one test. The `people` part passes these conditions:
  - Add the Person "Coach Maya" with the Topic "Running" and two interactions. Screenshot `04-person.png`.
  - In the Focus Zone, give the Action "Order running shoes" the Topic "Running". The row shows the chip. Screenshot `05-action-topic.png`.
  - Give the Goal "Run a 10K" the Topic "Running". The topic page now shows the Goal, the Action, both NeuroBits, and Coach Maya with her last interaction. Screenshot `06-topic-page-full.png`.
  - Restart the server and rebuild the App. The topic page is unchanged. Screenshot `07-after-restart.png`.
- [x] Perf: the Focus Zone probe with Topic chips on half the rows (gate 93.6 microseconds) and the Knowledge tab probe with People added. Measured on 2026-12-21: Focus Zone median 98.7 to 99.8 microseconds, a miss from one more widget per row. Knowledge tab 81 to 83, inside its gate. Accepted when you merged #31. The Focus Zone baseline is now 99 microseconds, so its gate is 119.
- [x] Review: you see the four screenshots. Slice 5 is done when you approve them.

## Phase 6: Notables and the annual review (slice 6)

Slice 6 closes the loop between living and reflecting. A **Notable** mark on Actions, Goals, Projects, NeuroBits, and People adds the item to that year's Remembrance collection. A **Remembrance** section in the Knowledge tab shows a year's Notables. A **Year** view in the Cycles tab holds the annual review: the year rolled up from the system, three reflection fields, and **Complete**.

The slice is done when `scripts/e2e.sh year` passes and you approve its screenshots. Every earlier scenario must keep passing.

### What Bradley's videos settle

- "We have a notable button. This is in projects, goals, across the system". Hitting it adds the item to the Remembrance collection, and "it pops up in the 2025 collection" (`oPyeiiJyGA8`).
- The Knowledge Zone holds "the topic vault ... the neurobits, people and remembrance" (`oPyeiiJyGA8`).
- "When you go into the notables page, you have a beautiful organized way to reflect on all these different parts of your life that you tagged in the moment as notable". This is "part of the reflection process" for the reviews (`oPyeiiJyGA8`).
- "At the highest level, we do an annual review and reflection and planning", above six DuoCycles, weekly reviews, and daily entries (`oPyeiiJyGA8`). The annual review is "a reflection on the past year and planning forward" (`_hbqV2C0MRM`).

### Decisions for phase 6

These are LifeOS decisions. Bradley's public videos do not settle them.

| Topic | Decision | Reason |
| --- | --- | --- |
| What can be Notable | Actions, Goals, Projects, NeuroBits, and People. | The kinds the outline names. Daily entries and reviews are already reflections. |
| Which year | A Notable belongs to the year of the day you mark it, the client's today. | "Tagged in the moment". A Goal marked in March 2027 shows in 2027. |
| One mark per item | An item is Notable at most once. Unmarking removes it. Marking again later puts it in the new day's year. | One collection entry per thing keeps Remembrance honest. |
| Why it mattered | A Notable has an optional one-line note, editable later. | The reflection is the point, and one line keeps marking quick. |
| Storing Notables | One `notables` table with one nullable foreign key per kind and a `CHECK` that exactly one is set, plus a unique key per item. | Real foreign keys, like the Action links in phase 3, with no table per kind. |
| Where the Notable control lives | Focus Zone rows: inside the existing **Link…** menu. Goal rows: inside **Topics…**. Project rows: a **Notable** text button. NeuroBit cards and person pages: a **Notable** button. Notable items show a small painted marker. | The Focus Zone frame has no room for another clickable per row (99 microsecond baseline), and menus cost nothing until opened. |
| Remembrance | A fourth Knowledge section with a year switcher. It groups Notables by kind, each with its title, the day marked, and its note, newest first. | Bradley's Notables page, organized for reflection. |
| Annual review | One per calendar year: three free-text fields (**Highlights**, **Lessons**, **Next year's focus**), **Complete** and **Reopen**, saved with a version. | "Reflection on the past year and planning forward" in three prompts. |
| Year roll-up | Computed on read: Actions completed in the year, Goals Completed whose target date falls in the year, each DuoCycle that starts in the year with its achieved priorities, weekly reviews completed out of the weeks in the year, and Notables counted by kind. | Goals keep no completion date, so the target date places them in a year. Like the weekly roll-up, a stored one would go stale. |
| Tracking | Still out. | The tracked fields are not public. |

### Data shape for slice 6

```rust
// crates/domain
id!(NotableId);
enum NotableItem { Action(ActionId), Goal(GoalId), Project(ProjectId), NeuroBit(NeuroBitId), Person(PersonId) }
struct Notable { id: NotableId, item: NotableItem, marked_on: NaiveDate, note: String }
impl Notable { fn year(&self) -> i32 }

struct AnnualReview { year: i32, highlights: String, lessons: String, next_focus: String, completed: bool, version: i64 }

struct YearRollup {                               // computed, never stored
	actions_completed: u32,
	goals_completed: Vec<Goal>,
	duo_cycles: Vec<(DuoCycle, u8 /* achieved */)>,
	weekly_reviews_completed: u32, weeks: u32,
	notables_by_kind: [(NotableKind, u32); 5],
}
```

### Pull requests in landing order

Every PR targets `main`. A PR that needs an unmerged one says which to merge first.

| PR | Change | Depends on | Review-gated |
| --- | --- | --- | --- |
| P6.1 | `Notable` in domain, the `notables` table, `MarkNotable`, `EditNotable`, `UnmarkNotable`, and `ListNotables(year)` with item titles | main | no |
| P6.2 | The Notable control on Focus Zone rows, Goal rows, Project rows, NeuroBit cards, and person pages, and the **Remembrance** section | P6.1 | yes |
| P6.3 | `AnnualReview` and `YearRollup` in domain, the `annual_reviews` table, `GetAnnualReview(year)` with its roll-up, and `SaveAnnualReview` | P6.1 | no |
| P6.4 | The **Year** view in the Cycles tab and the full `year` scenario | P6.2, P6.3 | yes |

P6.2 and P6.3 are independent and can be built at the same time.

### P6.1 Notables on the server

- [x] Depends on: main.
- [x] Files: `crates/domain/src/notable.rs`, `crates/domain/tests/notable.rs`, `crates/server/migrations/0013_notables.sql`, `proto/lifeos/v1/knowledge.proto`, `crates/server/src/{app,db,grpc}/notables.rs`, `crates/server/tests/notables.rs`.
- [x] Change: the `Notable` aggregate and table. `MarkNotable(id, item, today, note)` is idempotent by id, and an item already Notable gets `ALREADY_EXISTS`. `EditNotable(id, note)` changes the note. `UnmarkNotable(id)` removes the mark. `ListNotables(year)` returns that year's Notables newest first, each with its item's title and kind, and `ListNotables` with no year returns every Notable for the client to mark items.
- [x] Unit: `year()` is the year of `marked_on`. A Notable of each kind builds.
- [x] Live: in `crates/server/tests/notables.rs`, through gRPC only:
  - Marking one item of each kind lists all five in that year, newest first, with titles.
  - Marking the same item again with a new id gets `ALREADY_EXISTS`. Repeating the same mark returns it.
  - An unknown item gets `NOT_FOUND`.
  - Marked on 31 December 2026 lists in 2026, and marked on 1 January 2027 lists in 2027.
  - Unmarking then marking again in the next year moves the item.
  - The database refuses a row with two kinds set.
  - Notables survive a restart.
- [x] Perf: in `notables_perf.rs`, seed 500 Notables across 3 years and time `ListNotables(year)`. p95 must be 5 ms or less.

### P6.2 Notable controls and Remembrance

- [x] Depends on: P6.1.
- [x] Files: `crates/client/src/{notables.rs,remembrance.rs,focus_zone.rs,aspiration_dashboard.rs,neurobits.rs,people.rs,knowledge_zone.rs,worker.rs,app.rs}`, `crates/e2e/tests/year.rs`, `crates/e2e/src/lib.rs`.
- [x] Change:
  - The Notable control goes where the decisions table says. Marking asks for an optional one-line note. A Notable item shows a small painted marker that you can hover to see its note.
  - **Remembrance** in the Knowledge tab has a year switcher and lists Notables grouped by kind, newest first, with the day marked and the note. Each note can be edited inline, and each Notable can be unmarked.
- [x] Live: `scripts/e2e.sh year`, part `notables`. Pass conditions:
  - Mark the Action "Order running shoes" from its **Link…** menu with the note "First real running shoes". Mark the Goal "Run a 10K" from **Topics…**, the NeuroBit "Born to Run" from its card, and Coach Maya from her page. Notable rows show the marker. Screenshot `01-notable-marks.png`.
  - Remembrance for this year lists all four under their kinds. Screenshot `02-remembrance.png`.
  - Unmark "Born to Run" from Remembrance. Its card loses the marker.
  - Rebuild the App. Remembrance and the markers are unchanged.
- [x] Perf: the Focus Zone probe with half of the rows Notable (gate 119 microseconds, from the 99 microsecond baseline) and a Remembrance frame probe with 100 Notables (gate 500 microseconds).
- [x] Review: you see the two screenshots before merge.

### P6.3 The annual review on the server

- [x] Depends on: P6.1.
- [x] Files: `crates/domain/src/annual_review.rs`, `crates/domain/tests/annual_review.rs`, `crates/server/migrations/0014_annual_reviews.sql`, `proto/lifeos/v1/cycles.proto`, `crates/server/src/{app,db,grpc}/annual_reviews.rs`, `crates/server/tests/annual_reviews.rs`, `crates/server/tests/cycles_perf.rs`.
- [x] Change: the `AnnualReview` aggregate and table, keyed by year. `GetAnnualReview(year)` returns the review, at version 0 when none is stored, and its `YearRollup`. `SaveAnnualReview` carries a version. A completed review refuses changes until reopened, like the weekly review.
- [x] Unit: `YearRollup` puts an Action completed on 31 December in that year and one completed on 1 January in the next. It counts a Goal by its target date, a DuoCycle by its start, and the weeks of a year by their Mondays.
- [x] Live: in `crates/server/tests/annual_reviews.rs`, through gRPC only:
  - Seed a year with Actions completed across it, two Goals Completed (one with a target date in the next year), a DuoCycle with 2 of 3 priorities achieved, 3 completed weekly reviews, and Notables of three kinds. The roll-up matches every count exactly.
  - A stale save gets `ABORTED`.
  - Complete locks the review, and Reopen unlocks it.
  - The review survives a restart.
- [x] Perf: in `cycles_perf.rs`, seed a year as in P4.4 plus 100 Notables, and time `GetAnnualReview`. p95 must be 10 ms or less.

### P6.4 The Year view and the full scenario

- [x] Depends on: P6.2, P6.3.
- [x] Files: `crates/client/src/{year_review.rs,cycles_zone.rs,worker.rs,versioned.rs}`, `crates/e2e/tests/year.rs`, `crates/e2e/tests/cycles_perf.rs`.
- [x] Change: the Cycles tab gains a **Week** and **Year** switcher. The Year view has a year header with **‹** and **›**. It shows the roll-up as a compact summary (Actions completed, Goals completed by title, each DuoCycle with its achieved priorities, weekly reviews done out of the year's weeks, and Notables by kind, linking to Remembrance), then the three reflection fields, then **Complete** or **Reopen**.
- [x] Live: the full `scripts/e2e.sh year` scenario runs `notables` and `annual` in one test. The `annual` part passes these conditions:
  - The roll-up shows the completed Action, the Goal "Run a 10K" once it is Completed, the DuoCycle with its achieved priority, and three Notables after the unmark. Screenshot `03-year-rollup.png`.
  - Write the three fields and press **Complete**. The fields lock. Screenshot `04-annual-review-complete.png`.
  - **‹** shows last year's empty review. **›** comes back.
  - Restart the server and rebuild the App. The review, the roll-up, and Remembrance are unchanged. Screenshot `05-after-restart.png`.
- [x] Perf: the Year view frame probe with a full roll-up. Gate: median 500 microseconds or less. Re-run the Cycles week probe. Measured on 2026-12-21: Year view median 90.4 to 90.8 microseconds, Cycles week 130 to 134, Focus Zone 106 to 107.
- [x] Review: you see the three screenshots. Slice 6 is done when you approve them.

## Phase 7: Tracking (slice 7)

Slice 7 adds the "tracking" part of Bradley's daily entry (`oPyeiiJyGA8`). His tracked fields are not public, so LifeOS does not guess them. You define your own **Trackers**, such as "Sleep" in hours, "Energy" on a 1 to 5 scale, or "Ran" as yes or no. Each day's entry records a value per Tracker. The weekly review and the annual review roll the values up.

The slice is done when `scripts/e2e.sh tracking` passes and you approve its screenshots. Every earlier scenario must keep passing.

### Decisions for phase 7

These are LifeOS decisions. Bradley's public videos do not settle them.

| Topic | Decision | Reason |
| --- | --- | --- |
| Who defines Trackers | You do. LifeOS ships with none. | Bradley's fields are not public, and a fixed set would be a guess. |
| Tracker kinds | **Number** (with a unit such as "h" or "km", and 0 to 2 decimal places), **Scale** (1 to 5), and **Yes/No**. | These three cover sleep, mood, energy, habits, and distances. |
| How many | At most 8 active Trackers. | A daily entry has to stay quick to fill in. |
| Archiving | **Archive** hides a Tracker from new entries and keeps its history. An archived Tracker can be restored. Nothing is deleted. | Old weeks and years must still roll up. |
| A day's values | Optional per Tracker. One value per Tracker per day. Saving again replaces it, and **Clear** removes it. | Missing a day is normal and must not block anything. |
| Which days | Today and any past day, never a future day. | You record what happened. |
| Where you enter values | In the Focus Zone's **End of day** section, one compact control per active Tracker. | Bradley keeps the daily entry in the Focus Zone. |
| Where you define Trackers | A **Trackers** view in the Cycles tab, beside Week and Year. | Trackers are part of the cycles. |
| Weekly roll-up | Each day row shows its values. The week shows, per Tracker, the average for Number and Scale, or the count of yes days for Yes/No, and the number of days recorded. | A week is short enough to read every day. |
| Year roll-up | Per Tracker: the year's average or yes count, the days recorded, and the 12 monthly averages as a small bar row. | A year needs a trend, not 365 numbers. |

### Data shape for slice 7

```rust
// crates/domain
id!(TrackerId);
enum TrackerKind { Number { unit: Unit, decimals: u8 }, Scale, YesNo }
struct Tracker { id: TrackerId, name: TrackerName, kind: TrackerKind, archived: bool, position: u8, version: i64 }
enum TrackedValue { Number(Decimal), Scale(u8), Yes(bool) }   // checked against the Tracker's kind
struct TrackerEntry { tracker: TrackerId, on: NaiveDate, value: TrackedValue }

struct TrackerSummary { tracker: TrackerId, days_recorded: u32, average: Option<Decimal>, yes_days: Option<u32> }
// WeekRollup gains `trackers: Vec<TrackerSummary>` and each DayRollup gains its values.
// YearRollup gains `trackers: Vec<(TrackerSummary, [Option<Decimal>; 12])>`.
```

### Pull requests in landing order

Every PR targets `main`. A PR that needs an unmerged one says which to merge first.

| PR | Change | Depends on | Review-gated |
| --- | --- | --- | --- |
| P7.1 | `Tracker` and `TrackerEntry` in domain, the `trackers` and `tracker_entries` tables, `DefineTracker`, `SaveTracker`, `ListTrackers`, `RecordValue`, `ClearValue`, and `ListValues(from, to)` | main | no |
| P7.2 | The Trackers view in the Cycles tab, and the values in the Focus Zone's End of day section | P7.1 | yes |
| P7.3 | Tracker summaries in the week and year roll-ups on the server | P7.1 | no |
| P7.4 | Tracker values and summaries in the Week and Year views, and the full `tracking` scenario | P7.2, P7.3 | yes |

P7.2 and P7.3 are independent and can be built at the same time.

### P7.1 Trackers on the server

- [x] Depends on: main.
- [x] Files: `crates/domain/src/tracker.rs`, `crates/domain/tests/tracker.rs`, `crates/server/migrations/0015_trackers.sql`, `proto/lifeos/v1/cycles.proto`, `crates/server/src/{app,db,grpc}/trackers.rs`, `crates/server/tests/trackers.rs`.
- [x] Change: the `Tracker` aggregate and the `TrackerEntry` record, their tables, and these calls on CycleService: `DefineTracker` (idempotent by id), `SaveTracker` with a version (rename, archive, restore, move), `ListTrackers`, `RecordValue(tracker, on, value, today)`, `ClearValue(tracker, on)`, and `ListValues(from, to)`.
- [x] Unit: a ninth active Tracker fails. A Scale value of 0 or 6 fails. A Number with more decimals than allowed fails. A Yes/No value on a Number Tracker fails. A future date fails. Changing a Tracker's kind fails.
- [x] Live: in `crates/server/tests/trackers.rs`, through gRPC only:
  - Define one Tracker of each kind and record a value for each on two days. `ListValues` returns exactly those.
  - Recording again on the same day replaces the value, and Clear removes it.
  - Recording on an archived Tracker gets `FAILED_PRECONDITION`, and its old values still list.
  - Recording for tomorrow gets `INVALID_ARGUMENT`.
  - A stale save gets `ABORTED`.
  - Values survive a restart.
- [x] Perf: n/a until P7.3.

### P7.2 Trackers in the app

- [x] Depends on: P7.1.
- [x] Files: `crates/client/src/{trackers.rs,cycles_zone.rs,daily_entry.rs,focus_zone.rs,worker.rs,app.rs}`, `crates/e2e/tests/tracking.rs`, `crates/e2e/src/lib.rs`.
- [x] Change:
  - The Cycles tab's switcher gains **Trackers**. It lists active Trackers in order, with **New tracker** (name, kind, unit and decimals for Number), and with rename, **Archive**, and **Restore** for each. Archived Trackers show below.
  - The Focus Zone's **End of day** section shows one compact control per active Tracker: a number field with its unit, five scale dots, or a yes and no toggle. Each saves on change, and **Clear** removes the value.
- [x] Live: `scripts/e2e.sh tracking`, part `define`. Pass conditions:
  - Define "Sleep" (Number, h, 1 decimal), "Energy" (Scale), and "Ran" (Yes/No). Screenshot `01-trackers.png`.
  - Record Sleep 7.5, Energy 4, and Ran yes for today in the Focus Zone. Screenshot `02-end-of-day-values.png`.
  - An Energy click beyond 5 is impossible, and a Sleep value of "7.55" shows an inline error and stores nothing.
  - Rebuild the App. The values are unchanged.
- [x] Perf: the Focus Zone probe with 3 active Trackers. Gate: median 119 microseconds.
- [x] Review: you see the two screenshots before merge.

### P7.3 Tracker roll-ups on the server

- [x] Depends on: P7.1.
- [x] Files: `crates/domain/src/{weekly_review.rs,annual_review.rs,tracker.rs}`, `crates/domain/tests/{weekly_review.rs,annual_review.rs}`, `proto/lifeos/v1/cycles.proto`, `crates/server/src/{app,grpc}/{weekly_reviews,annual_reviews}.rs`, `crates/server/tests/{weekly_reviews.rs,annual_reviews.rs,cycles_perf.rs}`.
- [x] Change: `WeekRollup` gains each day's values and a `TrackerSummary` per Tracker. `YearRollup` gains a `TrackerSummary` and 12 monthly averages per Tracker. Archived Trackers count wherever they have values in the period.
- [x] Unit: the average of Sleep 7.5, 6.0, and 8.0 is 7.2 at one decimal place. Yes/No counts only yes days. A month with no values has no average, not 0. A value on 31 December counts in December.
- [x] Live: a seeded week and a seeded year match every summary exactly, through gRPC only.
- [x] Perf: re-run `GetWeeklyReview` (gate 10 ms) and `GetAnnualReview` (gate 10 ms) with 8 Trackers recorded every day for a year.

### P7.4 Tracking in the Week and Year views, and the full scenario

- [x] Depends on: P7.2, P7.3.
- [x] Files: `crates/client/src/{cycles_zone.rs,year_review.rs,worker.rs}`, `crates/e2e/tests/tracking.rs`, `crates/e2e/tests/cycles_perf.rs`.
- [x] Change:
  - Week view: each day row shows its values compactly, and a **Trackers** card shows each Tracker's week summary.
  - Year view: the roll-up card gains each Tracker's year summary with a 12-bar monthly row.
- [x] Live: the full `scripts/e2e.sh tracking` scenario runs `define` and `rollup` in one test. The `rollup` part passes these conditions:
  - Seed two more days of values through gRPC. The Week view shows each day's values, Sleep averaging 7.2, and Ran on 2 of 3 days. Screenshot `03-week-trackers.png`.
  - The Year view shows each Tracker's year summary and its monthly bars. Screenshot `04-year-trackers.png`.
  - Archive "Ran". It leaves the End of day section, and its history still shows in the Week view.
  - Restart the server and rebuild the App. Everything is unchanged. Screenshot `05-after-restart.png`.
- [x] Perf: the Week and Year view probes with 8 Trackers. Gate: median 500 microseconds each. Measured on 2026-12-21: Week 179 to 225, Year 155 to 203, Focus Zone 110.6 to 111.7 on a quiet machine.
- [x] Review: you see the three screenshots. Slice 7 is done when you approve them.

## Later phases (outline)

Each phase below gets its own detailed plan, with the same boxes, after the phase before it lands.

- None planned. Ideas so far: search across the system, and charts on the Year view.

Out of scope: the AI Layer, specialty pipelines, sync with other devices, and authentication. The server listens on `127.0.0.1` only.

## What stays unproven after phase 2

- The shipped `client` binary window is never clicked by a script. Decision D1 covers a screenshot-only check.
- The status values for Goals and Projects, the Focus Zone sort order, and the default priority of P2 are LifeOS decisions. Bradley's public videos do not settle them.
- The perf budgets are local numbers on one Mac. No other hardware is measured.
