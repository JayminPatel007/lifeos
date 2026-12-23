import assert from "node:assert/strict";
import { test } from "node:test";
import { emptyState } from "../src/day.ts";
import type { LifeOsError } from "../src/lifeos.ts";

const titleOf = (error: LifeOsError) => emptyState({ ok: false, error }, false).title;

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
