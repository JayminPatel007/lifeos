import assert from "node:assert/strict";
import { test } from "node:test";
import { cardItems, emptyState } from "../src/day.ts";
import type { LifeOsError, OpenAction } from "../src/lifeos.ts";

function action(id: string, starred = false): OpenAction {
  return {
    id,
    title: id,
    do_date: "2027-01-11",
    time: null,
    priority: "p2",
    timing: "today",
    starred,
    project: null,
    routine: null,
  };
}

const titleOf = (error: LifeOsError) => emptyState({ ok: false, error }, false).title;

test("the card lists starred Actions first, then keeps the server's order", () => {
  const open = [action("a"), action("b", true), action("c"), action("d", true)];

  assert.deepEqual(
    cardItems(open).map((a) => a.id),
    ["b", "d", "a", "c"],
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

  assert.equal(emptyState({ ok: true, value: [] }, false).title, "Nothing left today");
  assert.equal(titleOf({ kind: "unreachable", message }), "LifeOS is not running");
  assert.equal(titleOf({ kind: "cli-not-found", message }), "CLI not found");
  assert.equal(titleOf({ kind: "unreadable", message }), "Cannot show today");
});

test("an empty card says why, or that it shows development data", () => {
  const error = { kind: "unreachable", message: "start it" } as const;

  assert.equal(emptyState({ ok: false, error }, false).subtitle, "start it");
  assert.match(emptyState({ ok: true, value: [] }, true).subtitle, /development/);
});
