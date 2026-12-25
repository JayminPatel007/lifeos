import assert from "node:assert/strict";
import { test } from "node:test";
import { cardItems, EMPTY_TODAY, emptyState } from "../src/day.ts";
import type { LifeOsError, OpenAction } from "../src/lifeos.ts";

function action(id: string, starred = false): OpenAction {
  return {
    id,
    title: id,
    do_date: "2027-01-11",
    time: null,
    note: "",
    person: null,
    waiting_since: null,
    deadline: null,
    priority: "p2",
    timing: "today",
    starred,
    project: null,
    routine: null,
    neurobit_id: null,
    topic_ids: [],
  };
}

const titleOf = (error: LifeOsError) => emptyState({ ok: false, error }, false, EMPTY_TODAY).title;

test("the card lists starred Actions first, then keeps the server's order", () => {
  const open = [action("a"), action("b", true), action("c"), action("d", true)];

  assert.deepEqual(
    cardItems(open).map((a) => a.id),
    ["b", "d", "a", "c"],
  );
});

test("a time moves a starred Action of today up on the card", () => {
  const at = (id: string, time: string, change: Partial<OpenAction> = {}): OpenAction => ({
    ...action(id, true),
    time,
    ...change,
  });
  const open = [
    at("missed", "07:00", { timing: "backlog" }),
    action("untimed", true),
    at("noon", "12:00"),
    at("nine", "09:00"),
    at("other", "08:00", { starred: false }),
  ];

  assert.deepEqual(
    cardItems(open).map((a) => a.id),
    ["nine", "noon", "missed", "untimed", "other"],
  );
});

test("a star late in a long day is still on the card", () => {
  const open = [...Array(20).keys()].map((n) => action(String(n), n === 19));

  const items = cardItems(open);

  assert.equal(items.length, 12);
  assert.equal(items[0]?.id, "19");
});

test("each reason for an empty card has its own title", () => {
  const message = "why";

  assert.equal(emptyState({ ok: true, value: [] }, false, EMPTY_TODAY).title, "Nothing left today");
  assert.equal(titleOf({ kind: "unreachable", message }), "LifeOS is not running");
  assert.equal(titleOf({ kind: "cli-not-found", message }), "CLI not found");
  assert.equal(titleOf({ kind: "unreadable", message }), "Cannot show today");
});

test("an empty card says why, or that it shows development data", () => {
  const error = { kind: "unreachable", message: "start it" } as const;

  assert.equal(emptyState({ ok: false, error }, false, EMPTY_TODAY).subtitle, "start it");
  assert.match(emptyState({ ok: true, value: [] }, true, EMPTY_TODAY).subtitle, /development/);
});
