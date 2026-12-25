import assert from "node:assert/strict";
import { test } from "node:test";
import { backupCalls } from "../src/calls/backups.ts";
import type { Run, RunOptions } from "../src/cli.ts";
import { backupReason, backupTime } from "../src/words.ts";

// What `lifeos backup --json` prints, as crates/cli/tests/cli/backups.rs has it.
const DAILY = {
  id: "20261226-091200-daily",
  made_at: "2026-12-26T09:12:00+01:00",
  reason: "daily",
  bytes: 60_075,
};
const BEFORE = {
  id: "20261226-154500-before-restore",
  made_at: "2026-12-26T15:45:00+01:00",
  reason: "before-restore",
  bytes: 60_100,
};

/** The calls with one answer of `lifeos`, and what they ran. */
function callsWith(answer: object) {
  const ran: { args: string[]; options?: RunOptions }[] = [];
  const run: Run = async (document, args, options) => {
    ran.push({ args, options });
    return { ok: true, value: document.parse({ schema_version: 1, ...answer }) };
  };
  return { calls: backupCalls(run), ran };
}

test("the calls read what lifeos prints", async () => {
  const { id, made_at, reason } = DAILY;
  const list = callsWith({ backups: [DAILY, BEFORE] });
  const listed = await list.calls.backups();
  assert.deepEqual(listed.ok && listed.value.map((backup) => backup.id), [DAILY.id, BEFORE.id]);

  const create = callsWith({ backup: DAILY });
  assert.deepEqual(await create.calls.backUp(), { ok: true, value: { id, made_at, reason } });

  const restore = callsWith({ backup: DAILY, file: null, before_restore: BEFORE });
  const restored = await restore.calls.restoreBackup(DAILY.id);
  assert.equal(restored.ok && restored.value.id, BEFORE.id);

  const args = [list, create, restore].map(({ ran }) => ran[0]?.args);
  assert.deepEqual(args, [
    ["backup", "list"],
    ["backup", "create"],
    ["backup", "restore", DAILY.id],
  ]);
});

test("the extension waits longer than lifeos does", async () => {
  const create = callsWith({ backup: DAILY });
  await create.calls.backUp();
  const restore = callsWith({ before_restore: BEFORE });
  await restore.calls.restoreBackup(DAILY.id);

  // The limits in crates/cli/src/backup.rs, each with the 2 s for the list before it.
  assert.ok(create.ran[0]!.options!.timeout! > (60 + 2) * 1000);
  assert.ok(restore.ran[0]!.options!.timeout! > (10 * 60 + 2) * 1000);
});

test("a backup has the time on its own clock, and the year when it is another one", () => {
  const now = new Date(2026, 11, 26, 12);
  const time = (made_at: string) => backupTime({ ...DAILY, made_at }, now);

  assert.equal(time("2026-12-26T09:12:00+01:00"), "Sat 26 Dec, 09:12");
  assert.equal(time("2026-01-01T00:05:00+13:00"), "Thu 1 Jan, 00:05");
  assert.equal(time("2025-12-26T09:12:00+01:00"), "Fri 26 Dec 2025, 09:12");
});

test("a reason is in words", () => {
  const words = ["daily", "manual", "before-restore", "before-1.7.0"].map((reason) =>
    backupReason({ ...DAILY, reason }),
  );
  assert.deepEqual(words, ["Daily", "Manual", "Before a restore", "Before 1.7.0"]);
});
