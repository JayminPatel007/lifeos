import assert from "node:assert/strict";
import { test } from "node:test";
import { dateInWords, dayInWords, weeksBefore } from "../src/dates.ts";
import type { LifeOsError, ReviewedDay, WeekRollup } from "../src/lifeos.ts";
import {
  completeWarning,
  dayMarkdown,
  noCycleState,
  STEP_TITLES,
  stepFinding,
  trackerSummary,
} from "../src/week.ts";

const ID = "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71";

const rollup: WeekRollup = {
  days: [],
  asks_for_fixes: true,
  aspirations_without_goal: 2,
  unserved_aspirations: [],
  stalled_projects: 0,
  projects_without_action: [],
  duo_cycle: { week: 3 },
  trackers: [],
};

test("days read as a person writes them, across months and years", () => {
  assert.equal(dayInWords("2027-01-11"), "Mon 11 Jan");
  assert.equal(dateInWords("2027-03-07"), "7 Mar 2027");
  assert.equal(weeksBefore(new Date(2027, 0, 3, 23, 59), 0), "2027-01-03");
  assert.equal(weeksBefore(new Date(2027, 0, 3), 1), "2026-12-27");
});

test("the steps that look for something say what they found", () => {
  const found = Object.keys(STEP_TITLES).map((step) =>
    stepFinding(step as keyof typeof STEP_TITLES, rollup),
  );

  assert.deepEqual(found, [undefined, "2", "None", "Week 3 of 8", undefined]);
  assert.equal(stepFinding("duo-cycle-priorities", { ...rollup, duo_cycle: null }), "No DuoCycle");
  assert.equal(
    stepFinding("aspirations-without-goal", { ...rollup, asks_for_fixes: false }),
    undefined,
  );
});

test("completing a review says how many steps are open", () => {
  const review = (done: boolean[]) => ({
    week: "2027-01-11",
    steps: done.map((done) => ({ step: "pillars" as const, done })),
    notes: "",
    completed: false,
    version: 1,
  });

  assert.match(completeWarning(review([true, false, false])), /^2 steps are still open\./);
  assert.match(completeWarning(review([true, false])), /^1 step is still open\./);
  assert.match(completeWarning(review([true, true])), /^A complete review is read-only/);
});

test("a Tracker's week keeps the average as LifeOS wrote it", () => {
  const summary = { tracker: { id: ID, title: "Sleep" }, days_recorded: 5 };

  assert.equal(
    trackerSummary({ ...summary, average: "7.50", yes_days: null }),
    "7.50 on average, 5 days",
  );
  assert.equal(trackerSummary({ ...summary, average: null, yes_days: 3 }), "Yes on 3 of 5 days");
  assert.equal(
    trackerSummary({ ...summary, days_recorded: 0, average: null, yes_days: null }),
    "Not recorded",
  );
});

test("a day shows its text as it was typed, and not as Markdown", () => {
  const day: ReviewedDay = {
    date: "2027-01-11",
    actions_completed: 1,
    success: [{ id: ID, title: "Ship *it*", done: false }],
    reflection: "# Not a heading\n![x](https://example.com/x.png)",
    values: [{ tracker: { id: ID, title: "Sleep" }, value: "7.5" }],
  };

  const markdown = dayMarkdown(day);

  assert.match(markdown, /^1 Action completed/);
  assert.ok(markdown.includes("- Ship \\*it\\* (not done)"));
  assert.ok(markdown.includes("- Sleep: 7\\.5"));
  assert.ok(markdown.includes("\\# Not a heading  \n\\!\\[x\\]"));
});

test("no DuoCycle is not a failure, and names the app that starts one", () => {
  const stateOf = (error: LifeOsError) => noCycleState({ ok: false, error });

  const none = stateOf({ kind: "refused", code: "not_found", message: "no DuoCycle holds it" });
  assert.equal(none?.title, "No DuoCycle now");
  assert.match(none?.subtitle ?? "", /LifeOS app/);
  assert.equal(stateOf({ kind: "unreachable", message: "" })?.title, "LifeOS is not running");
});
