import assert from "node:assert/strict";
import { test } from "node:test";
import {
  actionPlace,
  aspirationMarkdown,
  canRate,
  entryMarkdown,
  entryPlace,
  filtered,
  found,
  linkCounts,
  markOf,
  mediaFields,
  nextStages,
  personMarkdown,
  topicMarkdown,
  urlProblem,
  type Collections,
} from "../src/knowledge-model.ts";
import type { ListedNeuroBit, SearchHit, TopicPage } from "../src/lifeos.ts";
import { plain } from "../src/plain.ts";

const topic = { id: "t", title: "Sleep", goals: 0, actions: 2, neurobits: 1, people: 0 };

test("Media moves only to the stages that LifeOS allows, and nothing else has one", () => {
  assert.deepEqual(nextStages({ stage: "plan" }), ["viewing", "completed"]);
  assert.deepEqual(nextStages({ stage: "viewing" }), ["completed"]);
  assert.deepEqual(nextStages({ stage: "completed" }), ["viewing"]);
  assert.deepEqual(nextStages({ stage: null }), []);
});

test("only completed Media can be rated", () => {
  assert.equal(canRate({ stage: "completed" }), true);
  for (const stage of ["plan", "viewing", null] as const) assert.equal(canRate({ stage }), false);
});

test("a filter shows one kind, and All shows every one", () => {
  const collections: Collections = {
    neurobits: [],
    people: [{ id: "p", name: "Ana", last_interaction: null, topics: [] }],
    topics: [topic],
  };

  assert.deepEqual(filtered(collections, "all"), collections);
  assert.deepEqual(filtered(collections, "topics"), { neurobits: [], people: [], topics: [topic] });
});

test("only Media sends a stage, and only completed Media a rating", () => {
  assert.deepEqual(mediaFields("media", "completed", "4"), { stage: "completed", rating: 4 });
  assert.deepEqual(mediaFields("media", "completed", ""), { stage: "completed" });
  assert.deepEqual(mediaFields("media", "viewing", "4"), { stage: "viewing" });
  assert.deepEqual(mediaFields("note", "completed", "4"), {});
});

test("a search shows the hits in their order, and then what links to a Topic with the words", () => {
  const bit = (id: string, topics: ListedNeuroBit["topics"] = []): ListedNeuroBit => ({
    ...{ id, title: id, kind: "note", stage: null, rating: null, url: null, topics },
  });
  const hit = (kind: SearchHit["kind"], id: string): SearchHit => ({
    ...{ kind, id, title: id, excerpt: `line of ${id}`, person_id: null, on: null, action: null },
    ...{ status: null, goal_id: null },
  });
  const sleep = [{ id: "t", title: "Sleep" }];
  const collections = {
    neurobits: [bit("a", sleep), bit("b"), bit("c", sleep), bit("d")],
    people: [],
    topics: [topic],
  };
  const talk = hit("interaction", "i");
  const hits = [hit("neurobit", "d"), hit("topic", "t"), hit("neurobit", "c"), talk];

  const shown = found(collections, hits, " sleep ");

  assert.deepEqual(
    shown.neurobits.map(({ id }) => id),
    ["d", "c", "a"],
  );
  assert.deepEqual([shown.topics, shown.interactions, shown.actions], [[topic], [talk], []]);
  assert.equal(shown.excerpts.get("c"), "line of c");
});

test("a search shows Life Aspirations apart from Goals and Projects, which keep their order", () => {
  const hit = (kind: SearchHit["kind"], id: string, status: string): SearchHit => ({
    ...{ kind, id, title: id, excerpt: "", person_id: null, on: null, action: null, status },
    goal_id: kind === "project" ? "g" : null,
  });
  const goal = hit("goal", "g", "active");
  const project = hit("project", "p", "on-hold");
  const home = hit("aspiration", "a", "active");

  const shown = found(
    { neurobits: [], people: [], topics: [] },
    [goal, project, home],
    "street party",
  );

  assert.deepEqual([shown.aspirations, shown.goals], [[home], [goal, project]]);
  assert.deepEqual([shown.actions, shown.entries], [[], []]);
});

test("a Life Aspiration's page has why it matters, and its Goals with their status", () => {
  const goal = { id: "g", target: "2027-05-31", starts_on: null, status: "not-started" as const };
  const home = { id: "a", title: "A home", why: "Our *table*", activity: "active" as const };

  assert.equal(
    aspirationMarkdown({ ...home, goals: [{ ...goal, title: "A street party" }] }),
    "# A home\n\nOur \\*table\\*\n\n## Goals\n\n- A street party (Not Started)",
  );
  assert.equal(
    aspirationMarkdown({ ...home, why: "", goals: [] }),
    "# A home\n\n## Goals\n\nNone yet.",
  );
});

test("a found Action says its day, and whether it is over or waits", () => {
  const open = {
    ...{ state: "open" as const, do_date: "2027-01-12" },
    ...{ waiting_since: null, completed_on: null, dropped_on: null },
  };

  assert.equal(actionPlace(open), "12 Jan 2027");
  assert.equal(actionPlace({ ...open, waiting_since: "2027-01-11" }), "Waiting, 12 Jan 2027");
  const done = { ...open, state: "done" as const, completed_on: "2027-01-10" };
  assert.equal(actionPlace(done), "Done 10 Jan 2027");
  const dropped = { ...open, state: "dropped" as const, dropped_on: "2027-01-11" };
  assert.equal(actionPlace(dropped), "Dropped 11 Jan 2027");
});

test("a found reflection or review says its day, week, DuoCycle, or year, and shows its whole text", () => {
  const entry = (kind: SearchHit["kind"], id: string, title: string): SearchHit => ({
    ...{ kind, id, title, excerpt: "", person_id: null, on: null, action: null },
    ...{ status: null, goal_id: null },
  });
  const day = entry("reflection", "2027-01-17", "Reflection");
  const week = entry("weekly-review", "2027-01-11", "Weekly review");
  const cycle = entry("duo-cycle-review", "2026-11-09", "DuoCycle review");
  const year = entry("annual-review", "2026", "Annual review");

  const shown = found(
    { neurobits: [], people: [], topics: [] },
    [day, week, cycle, year],
    "friends",
  );

  assert.deepEqual(shown.entries.map(entryPlace), [
    "17 Jan 2027",
    "Week of 11 Jan 2027",
    "From 9 Nov 2026",
    "2026",
  ]);
  assert.equal(entryMarkdown(day, { text: "One\ntwo" }), "# Reflection, 17 Jan 2027\n\nOne  \ntwo");
  assert.equal(
    entryMarkdown(year, { highlights: "", lessons: "See friends", next_focus: "" }),
    "# Annual review, 2026\n\n## Highlights\n\nNothing yet.\n\n## Lessons\n\nSee friends\n\n" +
      "## Focus for next year\n\nNothing yet.",
  );
});

test("a mark belongs to an item of its own kind", () => {
  const mark = { id: "m", item: { kind: "person", id: "x" }, marked_on: "2027-01-11", note: "" };

  assert.equal(markOf([mark], "person", "x"), mark);
  assert.equal(markOf([mark], "neurobit", "x"), undefined);
});

test("a Topic counts only what links to it", () => {
  assert.equal(linkCounts(topic), "2 Actions, 1 NeuroBit");
  assert.equal(linkCounts({ ...topic, actions: 0, neurobits: 0 }), "");
});

test("a URL is blank, or an address on the web", () => {
  for (const url of [undefined, " ", "https://example.com/a?b=c", " HTTP://example.com "]) {
    assert.equal(urlProblem(url), undefined);
  }
  for (const url of ["example.com", "ftp://example.com", "javascript:alert(1)", "https://"]) {
    assert.ok(urlProblem(url), url);
  }
});

test("typed text keeps its lines and indents, and no part of it is Markdown", () => {
  assert.equal(plain("one\ntwo\n\nthree"), "one  \ntwo\n\nthree");
  assert.equal(plain("  - [a](b)"), "\u00a0\u00a0\\- \\[a\\]\\(b\\)");
  assert.equal(plain("Zoë 👩‍👩‍👧 “hi”"), "Zoë 👩‍👩‍👧 “hi”");
});

test("a Person's page has the note, and each interaction with its day", () => {
  const person = { id: "p", title: "Ana" };
  const markdown = personMarkdown({
    person: { id: "p", name: "Ana", note: "Met in Porto", topics: [] },
    interactions: [
      {
        id: "i",
        person,
        on: "2027-01-11",
        note: "Had coffee",
        topics: [{ id: "t", title: "Sleep" }],
      },
    ],
  });

  for (const part of ["Met in Porto", "### 11 Jan 2027", "Had coffee", "About Sleep"]) {
    assert.ok(markdown.includes(part), part);
  }
});

test("a Topic's page has a section only for what links to it", () => {
  const page: TopicPage = {
    topic: { id: "t", title: "Sleep", description: "" },
    goals: [],
    open_actions: [{ id: "a", title: "Buy a pillow", do_date: "2027-01-12" }],
    recent_done: [],
    neurobits: [],
    people: [],
    interactions: [],
  };

  assert.ok(topicMarkdown(page).includes("## Open Actions\n\n- Buy a pillow, 12 Jan 2027"));
  assert.ok(!topicMarkdown(page).includes("## Goals"));
  assert.ok(topicMarkdown({ ...page, open_actions: [] }).includes("Nothing links to it."));
});
