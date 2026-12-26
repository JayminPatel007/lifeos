/** Actions, Goals, Routines, and Trackers against the real `lifeos` and a real server. */
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { test } from "node:test";
import {
  GOAL_CHANGES,
  measure,
  PROJECT_CHANGES,
  timeProblem,
  type Goal,
  type RoutineDays,
  type OpenAction,
  type Project,
} from "../src/lifeos.ts";
import { errorOf, startLifeOs, TODAY, valueOf } from "./real-server.ts";

const { lifeos, cli, sql } = await startLifeOs();

const ASPIRATION = randomUUID();
const OTHER_ASPIRATION = randomUUID();
const GOAL = randomUUID();
const PROJECT = randomUUID();
const [RUNNING, WRITING] = [randomUUID(), randomUUID()];
const NEUROBIT = randomUUID();
const [SLEEP, ENERGY, RAN] = [randomUUID(), randomUUID(), randomUUID()];
const ODD_TITLE = `--no-days "it" & $(whoami) 🏔️`;

cli("aspiration", "create", "Health", "--id", ASPIRATION);
cli("aspiration", "create", "Work", "--id", OTHER_ASPIRATION);
cli("topic", "create", "Running", "--id", RUNNING);
cli("topic", "create", "Writing", "--id", WRITING);
cli("neurobit", "create", "Pacing", "--kind", "note", "--id", NEUROBIT);
cli(
  "tracker",
  "create",
  "Sleep",
  "--kind",
  "number",
  "--unit",
  "h",
  "--decimals",
  "2",
  "--id",
  SLEEP,
);
cli("tracker", "create", "Energy", "--kind", "scale", "--id", ENERGY);
cli("tracker", "create", "Ran", "--kind", "yes-no", "--id", RAN);

/** Adds an Action, and answers a way to read it again from today's list. */
async function add(title: string, doDate = new Date(2027, 0, 11)) {
  const id = randomUUID();
  valueOf(await lifeos.add({ id, title, doDate, priority: "p2" }));
  return id;
}

async function read(id: string): Promise<OpenAction> {
  const found = valueOf(await lifeos.todayAndWaiting()).find((action) => action.id === id);
  assert.ok(found, "the Action is on today's list");
  return found;
}

test("a Goal, its Project, and its Routine come back as they were sent", async () => {
  const starts = "2027-03-01";
  const fields = { title: ODD_TITLE, aspirationId: ASPIRATION, target: "2027-06-30", starts };
  valueOf(await lifeos.addGoal(GOAL, fields));
  valueOf(await lifeos.addGoal(GOAL, fields));
  const project = { title: `-- ${ODD_TITLE}`, target: "2027-03-31" };
  valueOf(await lifeos.addProject(PROJECT, GOAL, project));
  valueOf(await lifeos.addProject(PROJECT, GOAL, project));
  const routine = randomUUID();
  const when: RoutineDays = { days: ["wed", "fri"], month_day: null };
  valueOf(await lifeos.addRoutine(routine, GOAL, { title: ODD_TITLE, when, starts }));

  const goal = {
    id: GOAL,
    title: ODD_TITLE,
    status: "not-started",
    target: "2027-06-30",
    starts_on: starts,
    aspiration: { id: ASPIRATION, title: "Health" },
  };
  assert.deepEqual(valueOf(await lifeos.goals()), [goal]);
  const shownRoutine = {
    id: routine,
    title: ODD_TITLE,
    status: "active",
    starts_on: starts,
    ...when,
  };
  assert.deepEqual(valueOf(await lifeos.goal(GOAL)), {
    ...goal,
    topics: [],
    tracker: null,
    number_to_reach: null,
    latest_value: null,
    projects: [{ id: PROJECT, status: "planned", ...project }],
    routines: [shownRoutine],
  });
  assert.deepEqual(valueOf(await lifeos.routines()), [
    { ...shownRoutine, goal: { id: GOAL, title: ODD_TITLE } },
  ]);
  assert.deepEqual(
    valueOf(await lifeos.aspirations()).map(({ title }) => title),
    ["Health", "Work"],
  );
});

test("a search finds a Goal, its Project, and its Life Aspiration, and each opens", async () => {
  const made = (...args: string[]) => JSON.parse(cli("--json", ...args));
  const home = made("aspiration", "create", "A home", "--why", "For a party").aspiration.id;
  const goal = made(
    ...["goal", "create", "Street party", "--aspiration", home, "--target", "2027-05-31"],
  ).goal.id;
  const project = made(
    ...["project", "create", "Party tent", "--goal", goal, "--target", "2027-04-30"],
  ).project.id;

  const hits = valueOf(await lifeos.search("party"));

  assert.deepEqual(
    hits.map(({ kind, id, status, goal_id }) => [kind, id, status, goal_id]),
    [
      ["goal", goal, "not-started", null],
      ["project", project, "planned", goal],
      ["aspiration", home, "active", null],
    ],
  );
  assert.equal(valueOf(await lifeos.goal(goal)).projects[0]?.id, project);
  const { why, goals } = valueOf(await lifeos.aspiration(home));
  assert.deepEqual([why, goals.map(({ id }) => id)], ["For a party", [goal]]);
});

test("a Goal says how close it is to its number", async () => {
  cli("goal", "tracker", GOAL, SLEEP, "--reach", "8");
  const latest = async () => valueOf(await lifeos.goal(GOAL));
  assert.equal(measure(await latest()), "Sleep, 8 to reach");
  cli("tracker", "record", SLEEP, "7.5");
  assert.equal(measure(await latest()), "Sleep, 7.5 of 8");
  cli("tracker", "clear", SLEEP);
  cli("goal", "tracker", GOAL, "--no-tracker");
});

test("an edit of one field leaves the others", async () => {
  const goal = async () => valueOf(await lifeos.goal(GOAL));
  const before = await goal();

  valueOf(await lifeos.editGoal(GOAL, { title: "--target" }));
  assert.deepEqual(await goal(), { ...before, title: "--target" });
  valueOf(await lifeos.editGoal(GOAL, { target: "2027-07-31" }));
  valueOf(await lifeos.editGoal(GOAL, { aspirationId: OTHER_ASPIRATION }));
  valueOf(await lifeos.editGoal(GOAL, { starts: "2027-04-01" }));
  assert.equal((await goal()).starts_on, "2027-04-01");
  valueOf(await lifeos.editGoal(GOAL, { starts: null }));
  assert.deepEqual(await goal(), {
    ...before,
    title: "--target",
    target: "2027-07-31",
    starts_on: null,
    aspiration: { id: OTHER_ASPIRATION, title: "Work" },
  });

  const [project] = before.projects;
  valueOf(await lifeos.editProject(PROJECT, { title: "Build a base" }));
  assert.deepEqual((await goal()).projects, [{ ...project, title: "Build a base" }]);
  valueOf(await lifeos.editProject(PROJECT, { target: "2027-04-30" }));
  assert.deepEqual((await goal()).projects, [
    { ...project, title: "Build a base", target: "2027-04-30" },
  ]);

  const [started] = before.routines;
  assert.ok(started);
  valueOf(await lifeos.editRoutine(started.id, { starts: null }));
  const routine = { ...started, starts_on: null };
  assert.deepEqual((await goal()).routines, [routine]);
  valueOf(await lifeos.editRoutine(routine.id, { title: "-Run" }));
  assert.deepEqual((await goal()).routines, [{ ...routine, title: "-Run" }]);
  for (const when of [
    { days: [], month_day: 31 },
    { days: [], month_day: null },
  ] satisfies RoutineDays[]) {
    valueOf(await lifeos.editRoutine(routine.id, { when }));
    assert.deepEqual((await goal()).routines, [{ ...routine, title: "-Run", ...when }]);
  }
});

test("the screens offer each status that the server takes, and no other", async () => {
  const goalStatuses = Object.keys(GOAL_CHANGES) as Goal["status"][];
  for (const from of goalStatuses) {
    for (const to of goalStatuses.filter((status) => status !== from)) {
      const status = from.replace("-", "_");
      sql(`UPDATE goals SET status = '${status}', dropped_on = NULL WHERE id = '${GOAL}'`);
      const offered = GOAL_CHANGES[from].some((change) => change.to === to);
      assert.equal((await lifeos.setGoalStatus(GOAL, to)).ok, offered, `Goal ${from} to ${to}`);
    }
  }
  const projectStatuses = Object.keys(PROJECT_CHANGES) as Project["status"][];
  for (const from of projectStatuses) {
    for (const to of projectStatuses.filter((status) => status !== from)) {
      sql(`UPDATE projects SET status = '${from.replace("-", "_")}' WHERE id = '${PROJECT}'`);
      const offered = PROJECT_CHANGES[from].some((change) => change.to === to);
      const answer = await lifeos.setProjectStatus(PROJECT, to);
      assert.equal(answer.ok, offered, `Project ${from} to ${to}`);
    }
  }
  valueOf(await lifeos.setGoalStatus(GOAL, "active"));
  valueOf(await lifeos.setProjectStatus(PROJECT, "active"));
});

test("a Routine goes on today's list once, and not while it is paused or dropped", async () => {
  const [routine] = valueOf(await lifeos.routines());
  assert.ok(routine);
  const onToday = async () =>
    valueOf(await lifeos.today()).filter((action) => action.routine?.id === routine.id);

  for (const [stop, status] of [
    [lifeos.pauseRoutine, "paused"],
    [lifeos.dropRoutine, "dropped"],
  ] as const) {
    valueOf(await stop(routine.id));
    assert.equal(valueOf(await lifeos.routines())[0]?.status, status);
    assert.equal(errorOf(await lifeos.addRoutineToday(routine.id)).kind, "refused");
    valueOf(await lifeos.resumeRoutine(routine.id));
  }

  valueOf(await lifeos.addRoutineToday(routine.id));
  valueOf(await lifeos.addRoutineToday(routine.id));
  assert.equal((await onToday()).length, 1);
});

test("a Routine without a Goal is upkeep", async () => {
  const id = randomUUID();
  const when: RoutineDays = { days: ["tue"], month_day: null };
  const fields = { title: "Take the bins out", when, starts: null };
  valueOf(await lifeos.addRoutine(id, undefined, fields));

  const bins = valueOf(await lifeos.routines()).find((routine) => routine.id === id);
  assert.deepEqual([bins?.goal, bins?.days], [null, ["tue"]]);
});

test("each change of an Action changes that and nothing else", async () => {
  const id = await add("Write the plan");
  let expected = await read(id);

  const changes: [() => Promise<unknown>, Partial<OpenAction>][] = [
    [async () => valueOf(await lifeos.rename(id, ODD_TITLE)), { title: ODD_TITLE }],
    [async () => valueOf(await lifeos.setPriority(id, "urgent")), { priority: "urgent" }],
    [async () => valueOf(await lifeos.setTime(id, "15:30")), { time: "15:30" }],
    [
      async () => valueOf(await lifeos.setProject(id, PROJECT)),
      { project: { id: PROJECT, title: "Build a base" } },
    ],
    [async () => valueOf(await lifeos.setNeuroBit(id, NEUROBIT)), { neurobit_id: NEUROBIT }],
    [async () => valueOf(await lifeos.setTopics(id, [RUNNING])), { topic_ids: [RUNNING] }],
    [async () => valueOf(await lifeos.setTopics(id, [WRITING])), { topic_ids: [WRITING] }],
    [async () => valueOf(await lifeos.star(expected)), { starred: true }],
    [async () => valueOf(await lifeos.unstar(expected)), { starred: false }],
    [async () => valueOf(await lifeos.setTopics(id, [])), { topic_ids: [] }],
    [async () => valueOf(await lifeos.setNeuroBit(id)), { neurobit_id: null }],
    [async () => valueOf(await lifeos.setProject(id)), { project: null }],
    [async () => valueOf(await lifeos.setTime(id, "")), { time: null }],
    [async () => valueOf(await lifeos.wait(id)), { waiting_since: "2027-01-11", timing: null }],
    [async () => valueOf(await lifeos.resume(id)), { waiting_since: null, timing: "today" }],
    [
      async () => valueOf(await lifeos.move(id, new Date(2027, 0, 9))),
      { do_date: "2027-01-09", timing: "backlog" },
    ],
  ];
  for (const [change, fields] of changes) {
    await change();
    expected = { ...expected, ...fields };
    assert.deepEqual(await read(id), expected);
  }
  valueOf(await lifeos.drop(id));
});

test("a Project lists its open Actions of any day, and no others", async () => {
  const [later, done] = [await add("Later", new Date(2027, 5, 1)), await add("Done")];
  for (const id of [later, done]) valueOf(await lifeos.setProject(id, PROJECT));
  await add("Of no Project");
  valueOf(await lifeos.complete(done));

  const actions = valueOf(await lifeos.projectActions(PROJECT));

  assert.deepEqual(
    actions.map(({ id, do_date }) => [id, do_date]),
    [[later, "2027-06-01"]],
  );
  valueOf(await lifeos.drop(later));
});

test("the choices of an Action have ids and titles", async () => {
  assert.deepEqual(
    valueOf(await lifeos.topics()).map(({ id, title }) => ({ id, title })),
    [
      { id: RUNNING, title: "Running" },
      { id: WRITING, title: "Writing" },
    ],
  );
  assert.deepEqual(
    valueOf(await lifeos.neurobits()).map(({ id, title }) => ({ id, title })),
    [{ id: NEUROBIT, title: "Pacing" }],
  );
});

test("the star of a Backlog Action brings it to today, unless today is full", async () => {
  const yesterday = new Date(2027, 0, 10);
  const late = await add("Late", yesterday);
  valueOf(await lifeos.star(await read(late)));
  assert.equal((await read(late)).starred, true);

  valueOf(await lifeos.starForToday(late));
  const moved = await read(late);
  assert.deepEqual([moved.timing, moved.starred], ["today", true]);
  assert.ok(cli("day", "show", "2027-01-10").includes(late), "yesterday keeps its star");

  for (const title of ["Two", "Three"]) valueOf(await lifeos.star(await read(await add(title))));
  const later = await add("Later", yesterday);
  assert.equal(errorOf(await lifeos.starForToday(later)).kind, "refused");
  assert.equal((await read(later)).timing, "backlog");
  assert.equal(errorOf(await lifeos.star(await read(await add("Four")))).kind, "refused");
});

test("the form and the server agree on what a time is", async () => {
  const id = await add("Call Ann");
  const times = ["00:00", "23:59", "24:00", "9:30", "9.30", "15:60", "-1:30", "3", "3pm", "03 PM"];
  times.push("3:30 pm", "12 a.m.", "0am", "13pm", "3:5 pm", "3 p.m");
  for (const time of times) {
    assert.equal((await lifeos.setTime(id, time)).ok, timeProblem(time) === undefined, time);
  }
});

test("each Tracker takes values of its kind as exact text", async () => {
  const values = async () => {
    const { date, trackers } = valueOf(await lifeos.trackers());
    assert.equal(date, TODAY);
    return Object.fromEntries(trackers.map(({ name, value_today }) => [name, value_today]));
  };
  assert.deepEqual(await values(), { Sleep: null, Energy: null, Ran: null });

  valueOf(await lifeos.record(SLEEP, "123456789.12", TODAY));
  valueOf(await lifeos.record(ENERGY, "4", TODAY));
  valueOf(await lifeos.record(RAN, "no", TODAY));
  assert.deepEqual(await values(), { Sleep: "123456789.12", Energy: "4", Ran: "no" });

  valueOf(await lifeos.record(SLEEP, "-7.5", TODAY));
  assert.match(errorOf(await lifeos.record(SLEEP, "7,5", TODAY)).message, /does not fit "Sleep"/);
  assert.equal((await values()).Sleep, "-7.5");

  valueOf(await lifeos.clearValue(SLEEP, TODAY));
  assert.deepEqual(await values(), { Sleep: null, Energy: "4", Ran: "no" });
});

test("a value goes to the day that the list shows", async () => {
  valueOf(await lifeos.record(ENERGY, "2", "2027-01-10"));

  const energy = valueOf(await lifeos.trackers()).trackers.find(({ id }) => id === ENERGY);
  assert.equal(energy?.value_today, "4");
});

test("an archived Tracker is not in the list", async () => {
  cli("tracker", "archive", RAN);

  const names = valueOf(await lifeos.trackers()).trackers.map(({ name }) => name);
  assert.deepEqual(names, ["Sleep", "Energy"]);
});
