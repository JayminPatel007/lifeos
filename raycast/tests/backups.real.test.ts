/** Runs the module against the real `lifeos` and a made-up menu bar program. */
import assert from "node:assert/strict";
import { EventEmitter, once } from "node:events";
import { after, test } from "node:test";
import { setTimeout } from "node:timers/promises";
import { Worker } from "node:worker_threads";
import { lifeOsAt } from "../src/lifeos.ts";
import { startMenu, type MadeBackup, type Menu } from "./fake-menu.ts";
import { errorOf, valueOf } from "./real-server.ts";

const DAILY = made("20261226-091200-daily", "2026-12-26T09:12:00+01:00");
const MANUAL = made("20261226-154500-manual", "2026-12-26T15:45:00+01:00");
const BEFORE = made("20261226-154500-before-restore", "2026-12-26T15:45:00+01:00");
const BUSY = "LifeOS is restoring a backup. Try again when it is done";

function made(id: string, made_at: string): MadeBackup {
  return { id, made_at, reason: id.slice(16), bytes: 60_075 };
}

const menu: Menu = {
  backups: [DAILY],
  create: async () => MANUAL,
  restore: async () => BEFORE,
};
const { lifeos, path, server, home, stop } = await startMenu(menu);
process.env.HOME = home;
after(stop);

/** What the extension keeps of a backup. */
const kept = ({ id, made_at, reason }: MadeBackup) => ({ id, made_at, reason });

test("the backups come as the menu bar program has them", async () => {
  assert.deepEqual(valueOf(await lifeos.backups()), [kept(DAILY)]);
});

test("a backup may take longer than any other command", async () => {
  menu.create = async () => {
    await setTimeout(1500);
    return MANUAL;
  };
  const impatient = lifeOsAt({ path, server, timeout: 1000 });

  assert.deepEqual(valueOf(await impatient.backUp()), kept(MANUAL));
});

test("a restore asks for that backup, waits, and answers how it was before", async () => {
  const asked: string[] = [];
  menu.restore = async (id) => {
    asked.push(id);
    await setTimeout(1500);
    return BEFORE;
  };
  const impatient = lifeOsAt({ path, server, timeout: 1000 });

  assert.deepEqual(valueOf(await impatient.restoreBackup(DAILY.id)), kept(BEFORE));
  assert.deepEqual(asked, [DAILY.id]);
});

test("Cancel is cancelled, and a refusal has the words of the menu", async () => {
  menu.restore = async () => undefined;
  assert.equal(errorOf(await lifeos.restoreBackup(DAILY.id)).kind, "cancelled");

  menu.restore = async () => BUSY;
  menu.create = async () => BUSY;
  for (const answer of [await lifeos.restoreBackup(DAILY.id), await lifeos.backUp()]) {
    assert.deepEqual(errorOf(answer), { kind: "refused", code: "refused", message: BUSY });
  }
});

test("when Raycast unloads the command, lifeos ends and the restore goes on", async () => {
  const steps = new EventEmitter();
  menu.restore = async (_, isGone) => {
    steps.emit("asked", isGone);
    await once(steps, "confirmed");
    steps.emit("restored");
    return BEFORE;
  };
  const asked = once(steps, "asked");
  const restored = once(steps, "restored");
  // Raycast runs a command in a worker, and unloads it with process.exit().
  const command = new Worker(
    `import(process.argv[2]).then(({ lifeOsAt }) => {
       void lifeOsAt(${JSON.stringify({ path, server })}).restoreBackup(${JSON.stringify(DAILY.id)});
       require("node:worker_threads").parentPort.once("message", () => process.exit());
     });`,
    { eval: true, argv: [new URL("../src/lifeos.ts", import.meta.url).href] },
  );
  const [isGone] = (await asked) as [() => boolean];
  assert.equal(isGone(), false);

  command.postMessage("unload");

  for (let i = 0; i < 100 && !isGone(); i++) await setTimeout(20);
  const nobodyWaits = isGone();
  steps.emit("confirmed");
  await restored;
  assert.ok(nobodyWaits, "the menu bar program still thinks that someone waits");
});

test("without a menu bar program it is unreachable", async () => {
  const nobody = lifeOsAt({ path, server: ["--server", "127.0.0.1:6001"] });

  assert.equal(errorOf(await nobody.backups()).kind, "unreachable");
});
