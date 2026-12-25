import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { dateOf, isoDate } from "../src/cli.ts";
import { changedFields } from "../src/fields.ts";
import { timeProblem, valueText, type RoutineDays, type Tracker } from "../src/lifeos.ts";
import { daysText, label } from "../src/words.ts";

test("a word of the CLI reads as a label", () => {
  assert.equal(label("on-hold"), "On Hold");
  assert.equal(label("p1"), "P1");
});

test("a Routine says when it comes", () => {
  const byWeek = (days: RoutineDays["days"]) => daysText({ days, month_day: null });
  assert.equal(byWeek(["mon", "fri"]), "Mon Fri");
  assert.equal(byWeek(["mon", "tue", "wed", "thu", "fri", "sat", "sun"]), "Every day");
  assert.equal(byWeek([]), "Added by hand");
  assert.equal(daysText({ days: [], month_day: 1 }), "Every month, day 1");
  assert.equal(daysText({ days: [], month_day: 31 }), "Every month, last day");
});

test("a value reads as its kind says, and keeps its exact text", () => {
  const tracker = (kind: Tracker["kind"], value_today: string | null, unit: string | null = null) =>
    valueText({ id: "t", name: "Any", archived: false, kind, unit, value_today });

  assert.equal(tracker("number", "7.50", "h"), "7.50 h");
  assert.equal(tracker("number", "0"), "0");
  assert.equal(tracker("scale", "4"), "4 of 5");
  assert.equal(tracker("yes-no", "no"), "No");
  assert.equal(tracker("yes-no", null), undefined);
});

test("an edit has only the fields that changed", () => {
  const before = { title: "Run", days: ["mon", "fri"] };

  assert.deepEqual(changedFields(before, { title: "Run", days: ["mon", "fri"] }), {});
  assert.deepEqual(changedFields(before, { title: "Run", days: [] }), { days: [] });
  assert.deepEqual(changedFields(before, { title: "Walk", days: ["mon", "fri"] }), {
    title: "Walk",
  });
});

test("a day keeps its date through a date picker", () => {
  for (const day of ["2027-01-01", "2027-03-28", "2027-10-31", "2027-12-31"]) {
    assert.equal(isoDate(dateOf(day)), day);
  }
});

test("a time is what docs/dates.md says, or empty", () => {
  const page = readFileSync(new URL("../../docs/dates.md", import.meta.url), "utf8");
  const listed = [...page.matchAll(/^\| `([^`]+)` \|/gm)].map(([, time]) => time);
  assert.ok(listed.length > 5);
  for (const time of [...listed, "", " ", "00:00", " 23:59 "]) {
    assert.equal(timeProblem(time), undefined, time);
  }
  for (const time of ["3", "24:00", "15:60", "15:30 pm", "0 am", "soon"])
    assert.ok(timeProblem(time), time);
});
