import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { test } from "node:test";
import { save, settle, type Draft } from "../src/draft.ts";
import { found } from "../src/knowledge-model.ts";
import type { NewNeuroBit } from "../src/lifeos.ts";
import { errorOf, startLifeOs, TODAY, valueOf } from "./real-server.ts";

const { lifeos, cli, stopServer } = await startLifeOs();

/** Runs the CLI as another program would. */
const elsewhere = (...args: string[]) => JSON.parse(cli("--json", ...args));

const LONG_TEXT = `--reflection "Ran 6 km", then said 'enough' & $(whoami) \`id\`.

- 👩‍👩‍👧 came for dinner 🏔️
	- Zoë said “naïve”, 100 % sure

# Not a heading \\n, and a last line: 日本語`;

const refusalOf = (answer: Parameters<typeof errorOf>[0]) => {
  const error = errorOf(answer);
  return error.kind === "refused" ? error.code : error.kind;
};

test("a reflection of several paragraphs comes back unchanged", async () => {
  assert.deepEqual(valueOf(await lifeos.reflection(TODAY)), { text: "", version: 0 });

  const saved = valueOf(await lifeos.reflect(TODAY, LONG_TEXT, 0));

  assert.equal(saved.text, LONG_TEXT);
  assert.deepEqual(valueOf(await lifeos.reflection(TODAY)), saved);
  assert.equal(valueOf(await lifeos.reflection("2027-01-10")).text, "");
});

test("a reflection can be longer than any argument, and can be cleared", async () => {
  const day = "2027-01-09";
  const long = "Slept well. 🏔️\n".repeat(100_000).trim();

  const saved = valueOf(await lifeos.reflect(day, long, 0));
  assert.equal(saved.text, long);

  assert.equal(valueOf(await lifeos.reflect(day, " \n", saved.version)).text, "");
});

test("a stale reflection changes nothing", async () => {
  const day = "2027-01-08";
  const opened = valueOf(await lifeos.reflection(day));
  elsewhere("day", "reflect", "--on", day, "--reflection", "Their words");

  assert.equal(errorOf(await lifeos.reflect(day, "My words", opened.version)).kind, "stale");
  assert.equal(errorOf(await lifeos.reflect(day, "", opened.version)).kind, "stale");

  assert.equal(valueOf(await lifeos.reflection(day)).text, "Their words");
});

test("the form keeps the typed text and has the newer one", async () => {
  const day = "2027-01-07";
  const source = {
    read: () => lifeos.reflection(day),
    write: (text: string, version: number) => lifeos.reflect(day, text, version),
  };
  const draft: Draft = { typed: "My words", base: valueOf(await source.read()) };
  elsewhere("day", "reflect", "--on", day, "--reflection", "Their words");

  const after = settle(draft, await save(draft, source));

  assert.equal(after.typed, "My words");
  assert.equal(after.newer?.text, "Their words");
  assert.equal(valueOf(await source.read()).text, "Their words");
});

test("a star elsewhere does not keep a reflection from being saved", async () => {
  const day = "2027-01-06";
  const source = {
    read: () => lifeos.reflection(day),
    write: (text: string, version: number) => lifeos.reflect(day, text, version),
  };
  const draft: Draft = { typed: "My words", base: valueOf(await source.read()) };
  const { action } = elsewhere("action", "add", "--do", day, "Fix the email");
  elsewhere("day", "star", action.id, "--on", day);

  assert.ok((await save(draft, source)).ok);

  const { day: entry } = elsewhere("day", "show", day);
  assert.equal(entry.reflection, "My words");
  assert.equal(entry.success.length, 1);
});

test("without a DuoCycle, it is not found", async () => {
  assert.equal(refusalOf(await lifeos.currentDuoCycle()), "not_found");
});

test("a priority is marked achieved and back", async () => {
  elsewhere(
    ...["duo-cycle", "create", "--start", TODAY],
    ...["--priority", "Run a 10K", "--priority", "Ship the beta"],
  );
  const cycle = valueOf(await lifeos.currentDuoCycle());
  assert.deepEqual([cycle.week, cycle.start, cycle.end], [1, TODAY, "2027-03-07"]);
  const second = cycle.priorities[1]!;

  const marked = valueOf(await lifeos.markAchieved(cycle.id, second, true));
  assert.deepEqual(
    marked.priorities.map(({ achieved }) => achieved),
    [false, true],
  );
  const back = valueOf(await lifeos.markAchieved(cycle.id, second, false));
  assert.equal(back.priorities[1]?.achieved, false);
});

test("a priority that moved elsewhere is not marked by its old number", async () => {
  const cycle = valueOf(await lifeos.currentDuoCycle());
  elsewhere("duo-cycle", "priority", "remove", "1");

  for (const priority of cycle.priorities) {
    const error = errorOf(await lifeos.markAchieved(cycle.id, priority, true));
    assert.equal(error.kind, "stale");
  }

  const now = valueOf(await lifeos.currentDuoCycle());
  assert.deepEqual(
    now.priorities.map(({ title, achieved }) => [title, achieved]),
    [["Ship the beta", false]],
  );
});

test("a weekly review is checked off, written, completed, and reopened", async () => {
  const sleep = elsewhere(
    ...["tracker", "create", "Sleep", "--kind", "number", "--unit", "h", "--decimals", "1"],
  ).tracker;
  elsewhere("tracker", "record", sleep.id, "7.5");

  const aspiration = elsewhere("aspiration", "create", "Health").aspiration.id;
  const goal = [
    "--goal",
    elsewhere("goal", "create", "Run", "--aspiration", aspiration, "--target", TODAY).goal.id,
  ];
  const project = elsewhere("project", "create", "Pick a race", ...goal, "--target", TODAY).project;
  elsewhere("project", "status", project.id, "active");

  const { review, rollup } = valueOf(await lifeos.weeklyReview("2027-01-13"));
  assert.deepEqual(rollup.unserved_aspirations, [{ id: aspiration, title: "Health" }]);
  assert.deepEqual(rollup.projects_without_action, [{ id: project.id, title: "Pick a race" }]);
  assert.equal(rollup.asks_for_fixes, true);
  assert.equal(review.week, TODAY);
  assert.equal(rollup.days.length, 7);
  assert.equal(rollup.days[0]?.reflection, LONG_TEXT);
  assert.equal(rollup.days[0]?.values[0]?.value, "7.5");
  assert.equal(rollup.duo_cycle?.week, 1);

  const checked = valueOf(await lifeos.checkStep(TODAY, "stalled-projects", true));
  assert.deepEqual(
    checked.steps.filter(({ done }) => done).map(({ step }) => step),
    ["stalled-projects"],
  );
  valueOf(await lifeos.checkStep(TODAY, "stalled-projects", false));

  const { version } = valueOf(await lifeos.reviewNotes(TODAY));
  const written = valueOf(await lifeos.writeReviewNotes(TODAY, LONG_TEXT, version));
  assert.equal(written.text, LONG_TEXT);

  assert.equal(errorOf(await lifeos.completeReview(review)).kind, "stale");
  const current = valueOf(await lifeos.weeklyReview(TODAY)).review;
  const complete = valueOf(await lifeos.completeReview(current));
  assert.equal(complete.completed, true);
  assert.equal(refusalOf(await lifeos.checkStep(TODAY, "pillars", true)), "refused");
  assert.equal(
    refusalOf(await lifeos.writeReviewNotes(TODAY, "Other", complete.version)),
    "refused",
  );

  const reopened = valueOf(await lifeos.reopenReview(complete));
  assert.equal(reopened.completed, false);
  assert.equal(reopened.notes, LONG_TEXT);
});

test("stale notes of a review change nothing", async () => {
  const week = "2027-01-04";
  const opened = valueOf(await lifeos.reviewNotes(week));
  elsewhere("weekly-review", "edit", "--week", week, "--notes", "Their words");

  const error = errorOf(await lifeos.writeReviewNotes(week, "My words", opened.version));

  assert.equal(error.kind, "stale");
  assert.equal(valueOf(await lifeos.reviewNotes(week)).text, "Their words");
});

test("the Trackers have today's value as exact text", async () => {
  elsewhere("tracker", "create", "Energy", "--kind", "scale");

  const { trackers } = valueOf(await lifeos.trackers());

  assert.deepEqual(
    trackers.map(({ name, unit, value_today }) => [name, unit, value_today]),
    [
      ["Sleep", "h", "7.5"],
      ["Energy", null, null],
    ],
  );
});

const newTopic = (title: string) => elsewhere("topic", "create", title).topic.id as string;

function newNeuroBit(fields: Partial<NewNeuroBit> = {}): NewNeuroBit {
  return {
    id: randomUUID(),
    title: "--kind of “odd”",
    kind: "media",
    url: "",
    body: "",
    topicIds: [],
    ...fields,
  };
}

test("a NeuroBit comes back as it was sent, moves along, and is rated", async () => {
  const topicIds = [newTopic("Sleep"), newTopic("Health")];
  const sent = newNeuroBit({ url: " https://example.com/a?b=c ", body: LONG_TEXT, topicIds });

  const added = valueOf(await lifeos.addNeuroBit(sent));
  assert.equal(added.title, sent.title);
  assert.equal(added.url, "https://example.com/a?b=c");
  assert.equal(added.body, LONG_TEXT);
  assert.equal(added.stage, "plan");
  assert.deepEqual(added.topics.map(({ id }) => id).sort(), [...topicIds].sort());
  assert.deepEqual(valueOf(await lifeos.neurobit(sent.id)), added);

  assert.equal(refusalOf(await lifeos.rate(sent.id, 4)), "refused");
  valueOf(await lifeos.setStage(sent.id, "completed"));
  assert.equal(valueOf(await lifeos.rate(sent.id, 4)).rating, 4);
  assert.equal(valueOf(await lifeos.rate(sent.id, null)).rating, null);
  valueOf(await lifeos.rate(sent.id, 5));
  const again = valueOf(await lifeos.setStage(sent.id, "viewing"));
  assert.deepEqual([again.stage, again.rating], ["viewing", null]);

  const page = valueOf(await lifeos.topic(topicIds[0]!));
  assert.deepEqual(
    page.neurobits.map(({ id }) => id),
    [sent.id],
  );
  assert.equal(valueOf(await lifeos.topics()).find(({ title }) => title === "Sleep")?.neurobits, 1);
});

test("a NeuroBit is added once, and a changed retry says that the first one is there", async () => {
  const sent = newNeuroBit({ title: "A note", kind: "note" });
  valueOf(await lifeos.addNeuroBit(sent));
  valueOf(await lifeos.addNeuroBit({ ...sent, title: " A note " }));

  assert.equal(refusalOf(await lifeos.addNeuroBit({ ...sent, body: "More" })), "conflict");

  const notes = valueOf(await lifeos.neurobits()).filter(({ kind }) => kind === "note");
  assert.deepEqual(
    notes.map(({ title, stage }) => [title, stage]),
    [["A note", null]],
  );
});

test("a book that is finished is added with its rating, once", async () => {
  const sent = newNeuroBit({ title: "80/20", stage: "completed", rating: 4 });

  const added = valueOf(await lifeos.addNeuroBit(sent));

  assert.deepEqual([added.stage, added.rating], ["completed", 4]);
  assert.deepEqual(valueOf(await lifeos.addNeuroBit(sent)), added);
  assert.equal(refusalOf(await lifeos.addNeuroBit({ ...sent, rating: 5 })), "conflict");
});

test("a search finds a word in a text, also one that looks like a flag", async () => {
  const sent = newNeuroBit({ title: "Pacing", kind: "note", body: "By --heart-rate, not pace." });
  valueOf(await lifeos.addNeuroBit(sent));

  const hits = valueOf(await lifeos.search("--heart-rate"));

  assert.deepEqual(
    hits.map(({ kind, id, excerpt }) => [kind, id, excerpt]),
    [["neurobit", sent.id, sent.body]],
  );
  assert.deepEqual(valueOf(await lifeos.search("swimming")), []);
});

test("a found Action opens with its note, also when it is done", async () => {
  const add = (title: string, ...flags: string[]): string =>
    elsewhere("action", "add", title, ...flags).action.id;
  const open = add("Send the invites", "--do", "2027-03-01", "--note", "Ask Omar\nfirst");
  const done = add("Design the invites", "--do", "2027-01-04");
  elsewhere("action", "complete", done, "--on", "2027-01-05");

  const { actions } = found(
    { neurobits: [], people: [], topics: [] },
    valueOf(await lifeos.search("invites")),
    "invites",
  );

  assert.deepEqual(
    actions.map((action) => [action.id, action.state, action.excerpt]),
    [
      [open, "open", "Ask Omar first"],
      [done, "done", ""],
    ],
  );
  assert.equal(valueOf(await lifeos.action(actions[0]!)).note, "Ask Omar\nfirst");
  assert.equal(valueOf(await lifeos.action(actions[1]!)).completed_on, "2027-01-05");
});

test("a found reflection and review open with their whole text", async () => {
  const day = "2026-12-20";
  valueOf(await lifeos.reflect(day, "No friends over.\nAgain.", 0));
  valueOf(await lifeos.writeReviewNotes("2026-12-14", "Called two friends", 0));
  elsewhere("duo-cycle", "create", "--start", "2026-11-09", "--priority", "Run");
  elsewhere("duo-cycle", "review", "edit", "--on", "2026-11-09", "--notes", "More friends");
  elsewhere("annual-review", "edit", "2026", "--lessons", "See friends first");

  const hits = valueOf(await lifeos.search("friends"));

  assert.deepEqual(
    hits.map(({ kind, id, title }) => [kind, id, title]),
    [
      ["reflection", day, "Reflection"],
      ["weekly-review", "2026-12-14", "Weekly review"],
      ["duo-cycle-review", "2026-11-09", "DuoCycle review"],
      ["annual-review", "2026", "Annual review"],
    ],
  );
  assert.equal(valueOf(await lifeos.reflection(hits[0]!.id)).text, "No friends over.\nAgain.");
  assert.equal(valueOf(await lifeos.reviewNotes(hits[1]!.id)).text, "Called two friends");
  assert.equal(valueOf(await lifeos.duoCycleNotes(hits[2]!.id)).text, "More friends");
  assert.equal(valueOf(await lifeos.annualReview(hits[3]!.id)).lessons, "See friends first");
});

test("an interaction is logged once, and shows on the Person's page", async () => {
  const personId = elsewhere("person", "create", "Ana Silva", "--note", "Met in Porto").person.id;
  const sent = { id: randomUUID(), personId, on: "2027-01-10", note: LONG_TEXT, topicIds: [] };

  valueOf(await lifeos.logInteraction(sent));
  valueOf(await lifeos.logInteraction(sent));
  assert.equal(refusalOf(await lifeos.logInteraction({ ...sent, note: "" })), "conflict");

  const { person, interactions } = valueOf(await lifeos.person(personId));
  assert.equal(person.note, "Met in Porto");
  assert.deepEqual(
    interactions.map(({ on, note }) => [on, note]),
    [["2027-01-10", LONG_TEXT]],
  );
  assert.equal(valueOf(await lifeos.people())[0]?.last_interaction, "2027-01-10");
});

test("a Person is marked Notable once, and unmarked", async () => {
  const itemId = valueOf(await lifeos.people())[0]!.id;
  const mark = { id: randomUUID(), kind: "person", itemId, note: '--first "try"' } as const;

  valueOf(await lifeos.markNotable(mark));
  assert.equal(valueOf(await lifeos.markNotable({ ...mark, note: "Second" })).note, "Second");
  errorOf(await lifeos.markNotable({ ...mark, id: randomUUID() }));

  const [only, ...others] = valueOf(await lifeos.notables());
  assert.deepEqual(only?.item, { kind: "person", id: itemId });
  assert.deepEqual(others, []);

  valueOf(await lifeos.unmarkNotable(mark.id));
  assert.deepEqual(valueOf(await lifeos.notables()), []);
});

test("the Guiding Principles come as they were written", async () => {
  assert.equal(valueOf(await lifeos.guidingPrinciples()), "");
  const page = "# Truth\n\n==Early==, and\nkindly 🏔️\n\n- [ ] Move";
  elsewhere("principles", "edit", "--text", page);
  assert.equal(valueOf(await lifeos.guidingPrinciples()), page);
});

test("a stopped server is unreachable", async () => {
  await stopServer();

  assert.equal(errorOf(await lifeos.reflect(TODAY, "Lost?", 1)).kind, "unreachable");
  assert.equal(errorOf(await lifeos.addNeuroBit(newNeuroBit())).kind, "unreachable");
});
