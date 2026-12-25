import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { after, test } from "node:test";
import { z } from "zod";
import { only, runnerOf } from "../src/cli.ts";
import { fromPreferences, lifeOsAt, titleProblem } from "../src/lifeos.ts";

const dir = mkdtempSync(join(tmpdir(), "lifeos-raycast-"));
after(() => rmSync(dir, { recursive: true }));

const ID = "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71";

// Every key that the real `lifeos today --json` prints.
const TODAY = JSON.stringify({
  schema_version: 1,
  date: "2027-01-11",
  open: [
    {
      id: "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71",
      title: "Fix the sign-up email",
      state: "open",
      do_date: "2027-01-11",
      time: "15:30",
      note: "Ask Ana for the logs",
      person: { id: "0198b1c2-3333-7a10-9c44-5a1f0e6b2d71", title: "Ana" },
      waiting_since: null,
      deadline: null,
      priority: "p1",
      completed_on: null,
      dropped_on: null,
      timing: "today",
      starred: true,
      project: { id: "0198b1c2-1111-7a10-9c44-5a1f0e6b2d71", title: "Open Fieldnote" },
      routine: null,
      neurobit_id: null,
      topic_ids: [],
    },
  ],
  completed_today: [
    {
      id: "0198b1c2-2222-7a10-9c44-5a1f0e6b2d71",
      title: "Buy milk",
      state: "done",
      do_date: "2027-01-11",
      time: null,
      priority: "p2",
      completed_on: "2027-01-11",
      dropped_on: null,
      timing: null,
      project: null,
      routine: null,
      neurobit_id: null,
      topic_ids: [],
    },
  ],
});

let programs = 0;

/** A program in place of `lifeos` that keeps its arguments and gives one answer. */
function standIn({ stdout = "", stderr = "", exit = 0, hangs = false }) {
  const home = join(dir, String(++programs));
  mkdirSync(home);
  const path = join(home, "lifeos");
  const args = join(home, "args.json");
  writeFileSync(
    path,
    `#!${process.execPath}
require("node:fs").writeFileSync(${JSON.stringify(args)}, JSON.stringify(process.argv.slice(2)));
process.stdout.write(${JSON.stringify(stdout)});
process.stderr.write(${JSON.stringify(stderr)});
process.exitCode = ${exit};
${hangs ? "setInterval(() => {}, 1000);" : ""}`,
    { mode: 0o755 },
  );
  return { path, args: (): string[] => JSON.parse(readFileSync(args, "utf8")) };
}

const at = (path: string) => lifeOsAt({ path, server: ["--dev"] });

/** What `today` answers when `lifeos` fails with this error. */
async function errorOf(code: string, exit: number) {
  const stderr = JSON.stringify({ error: { code, message: `about ${code}` } });
  return at(standIn({ stderr, exit }).path).today();
}

test("today has the open Actions", async () => {
  const program = standIn({ stdout: TODAY });

  const today = await at(program.path).today();

  assert.deepEqual(today, {
    ok: true,
    value: [
      {
        id: ID,
        title: "Fix the sign-up email",
        do_date: "2027-01-11",
        time: "15:30",
        note: "Ask Ana for the logs",
        person: { id: "0198b1c2-3333-7a10-9c44-5a1f0e6b2d71", title: "Ana" },
        waiting_since: null,
        deadline: null,
        priority: "p1",
        timing: "today",
        starred: true,
        project: { id: "0198b1c2-1111-7a10-9c44-5a1f0e6b2d71", title: "Open Fieldnote" },
        routine: null,
        neurobit_id: null,
        topic_ids: [],
      },
    ],
  });
  assert.deepEqual(program.args(), ["--dev", "--json", "today"]);
});

test("an older LifeOS that has no list of what waits still answers", async () => {
  const older = await at(standIn({ stdout: TODAY }).path).todayAndWaiting();
  assert.equal(older.ok && older.value.length, 1);

  const { open, ...rest } = JSON.parse(TODAY);
  const waiting = [{ ...open[0], timing: null, waiting_since: "2027-01-08" }];
  const stdout = JSON.stringify({ ...rest, open, waiting });
  const today = await at(standIn({ stdout }).path).todayAndWaiting();
  assert.deepEqual(today.ok && today.value.map((a) => a.waiting_since), [null, "2027-01-08"]);
});

for (const title of ["-5 °C, wear gloves", "--prod", `say "hi" to 'Ann' $(whoami) \`id\` 🏔️`]) {
  test(`add passes the title ${title} as it is`, async () => {
    const program = standIn({
      stdout: JSON.stringify({ schema_version: 1, action: { id: ID, title } }),
    });

    const added = await at(program.path).add({
      id: ID,
      title,
      doDate: new Date(2027, 0, 9, 23, 59),
      priority: "p2",
      projectId: "0198b1c2-1111-7a10-9c44-5a1f0e6b2d71",
    });

    assert.deepEqual(added, { ok: true, value: { id: ID, title } });
    assert.deepEqual(program.args(), [
      ...["--dev", "--json", "action", "add", "--id", ID, "--do", "2027-01-09"],
      ...["--priority", "p2", "--project", "0198b1c2-1111-7a10-9c44-5a1f0e6b2d71"],
      ...["--", title],
    ]);
  });
}

test("a missing program is cli-not-found", async () => {
  const path = join(dir, "nothing", "lifeos");

  const today = await at(path).today();

  assert.ok(!today.ok);
  assert.equal(today.error.kind, "cli-not-found");
  assert.ok(today.error.message.includes(path));
});

test("a file that is no program is cli-not-found", async () => {
  const path = join(dir, "text");
  writeFileSync(path, "hello");

  const today = await at(path).today();

  assert.ok(!today.ok);
  assert.equal(today.error.kind, "cli-not-found");
});

test("unreachable keeps the message", async () => {
  assert.deepEqual(await errorOf("unreachable", 3), {
    ok: false,
    error: { kind: "unreachable", message: "about unreachable" },
  });
});

test("a program that hangs is unreachable", async () => {
  const { path } = standIn({ hangs: true });

  const today = await lifeOsAt({ path, server: ["--dev"], timeout: 300 }).today();

  assert.ok(!today.ok);
  assert.equal(today.error.kind, "unreachable");
});

test("each refusal keeps its code and the server's words", async () => {
  for (const code of ["not_found", "conflict", "invalid", "refused"]) {
    assert.deepEqual(await errorOf(code, 4), {
      ok: false,
      error: { kind: "refused", code, message: `about ${code}` },
    });
  }
});

test("any other error keeps its message", async () => {
  for (const [code, exit] of [
    ["usage", 2],
    ["internal", 1],
    ["new_in_a_later_version", 1],
  ] as const) {
    assert.deepEqual(await errorOf(code, exit), {
      ok: false,
      error: { kind: "other", message: `about ${code}` },
    });
  }
});

test("a wrong schema_version says so", async () => {
  const { path } = standIn({ stdout: JSON.stringify({ schema_version: 2, open: "new shape" }) });

  const today = await at(path).today();

  assert.ok(!today.ok);
  assert.equal(today.error.kind, "unreadable");
  assert.match(today.error.message, /version 2/);
});

test("output that is not the expected JSON is unreadable", async () => {
  for (const program of [
    { stdout: "" },
    { stdout: "Monday, 11 January 2027" },
    { stdout: JSON.stringify({ open: [] }) },
    { stdout: TODAY.replace('"starred":true,', "") },
    { stderr: "thread 'main' panicked", exit: 101 },
  ]) {
    const today = await at(standIn(program).path).today();

    assert.ok(!today.ok);
    assert.equal(today.error.kind, "unreadable");
  }
});

test("the preferences choose the server and expand ~", async () => {
  const program = standIn({ stdout: TODAY });
  process.env.HOME = dirname(program.path);

  for (const [instance, flag, isDevelopment] of [
    ["development", "--dev", true],
    ["production", "--prod", false],
  ] as const) {
    const choice = fromPreferences({ instance, lifeosPath: "~/lifeos" });

    assert.equal((await choice.lifeos.today()).ok, true);
    assert.equal(program.args()[0], flag);
    assert.equal(choice.isDevelopment, isDevelopment);
  }
});

test("a title has 1 to 200 characters after trimming", () => {
  assert.equal(titleProblem(), "Title is required");
  assert.equal(titleProblem("  "), "Title is required");
  assert.equal(titleProblem(` ${"🏔".repeat(200)} `), undefined);
  assert.equal(titleProblem("x".repeat(201)), "Title is longer than 200 characters");
});

test("a text that changed elsewhere is stale", async () => {
  assert.deepEqual(await errorOf("stale", 4), {
    ok: false,
    error: { kind: "stale", message: "about stale" },
  });
});

test("a long text reaches the program through its stdin", async () => {
  const text = `Ran "6 km" & $(whoami).\n\n- 👩‍👩‍👧 came\n${"x".repeat(200_000)}`;
  const run = runnerOf({
    path: "/bin/sh",
    server: ["-c", 'printf "{\\"schema_version\\":1,\\"n\\":%d}" "$(wc -c)"'],
  });

  const answer = await run(only("n", z.number()), [], { stdin: text });

  assert.deepEqual(answer, { ok: true, value: Buffer.byteLength(text) });
});

test("a program that never reads its stdin still answers", async () => {
  const run = runnerOf({ path: standIn({ stdout: TODAY }).path, server: [] });

  assert.ok((await run(only("date", z.string()), [], { stdin: "x".repeat(200_000) })).ok);
});

test("a restore that the user cancels is no refusal", async () => {
  assert.deepEqual(await errorOf("cancelled", 4), {
    ok: false,
    error: { kind: "cancelled", message: "about cancelled" },
  });
});
