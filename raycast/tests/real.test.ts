/** Runs the module against the real `lifeos` and a real server. */
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { test } from "node:test";
import { titleProblem, type NewAction } from "../src/lifeos.ts";
import { errorOf, startLifeOs, valueOf } from "./real-server.ts";

const PROJECT = "0198b1c2-1111-7a10-9c44-5a1f0e6b2d71";

const { lifeos, sql, stopServer } = await startLifeOs();

const ODD_TITLE = `--drop "it" & $(whoami) \`id\` 'now' 🏔️`;

function newAction(title: string, fields: Partial<NewAction> = {}): NewAction {
  return {
    id: randomUUID(),
    title,
    doDate: new Date(2027, 0, 11),
    priority: "p2",
    ...fields,
  };
}

const openTitles = async () => valueOf(await lifeos.today()).map((action) => action.title);

test("a new day is empty", async () => {
  assert.deepEqual(valueOf(await lifeos.today()), []);
  assert.deepEqual(valueOf(await lifeos.activeProjects()), []);
});

test("an Action with an odd title and a Project comes back as it was sent", async () => {
  sql(
    `INSERT INTO life_aspirations (id, title, why, activity) VALUES ('${PROJECT}', 'Work', '', 'active');
     INSERT INTO goals (id, aspiration_id, title, target, status, created_on)
       VALUES ('${PROJECT}', '${PROJECT}', 'Launch', '2027-06-30', 'active', '2027-01-04');
     INSERT INTO projects (id, goal_id, title, target, status)
       VALUES ('${PROJECT}', '${PROJECT}', 'Open Fieldnote', '2027-03-31', 'active');`,
  );
  const project = { id: PROJECT, title: "Open Fieldnote" };
  assert.deepEqual(valueOf(await lifeos.activeProjects()), [project]);

  const sent = newAction(ODD_TITLE, {
    doDate: new Date(2027, 0, 10),
    priority: "urgent",
    projectId: PROJECT,
  });
  valueOf(await lifeos.add(sent));

  assert.deepEqual(valueOf(await lifeos.today()), [
    {
      id: sent.id,
      title: ODD_TITLE,
      do_date: "2027-01-10",
      time: null,
      note: "",
      person: null,
      waiting_since: null,
      deadline: null,
      priority: "urgent",
      timing: "backlog",
      starred: false,
      project,
      routine: null,
      neurobit_id: null,
      topic_ids: [],
    },
  ]);
  valueOf(await lifeos.drop(sent.id));
});

test("complete, reopen, move, and drop change what is open", async () => {
  const { id } = valueOf(await lifeos.add(newAction("Buy milk")));

  valueOf(await lifeos.complete(id));
  assert.deepEqual(await openTitles(), []);

  valueOf(await lifeos.reopen(id));
  assert.deepEqual(await openTitles(), ["Buy milk"]);

  valueOf(await lifeos.moveToTomorrow(id));
  assert.deepEqual(await openTitles(), []);

  valueOf(await lifeos.drop(id));
  const error = errorOf(await lifeos.moveToTomorrow(id));
  assert.equal(error.kind, "refused");
  assert.match(error.message, /dropped/i);
});

test("a retry with the same id adds once, and with another title is a conflict", async () => {
  const sent = newAction("Call Ann");
  valueOf(await lifeos.add(sent));
  valueOf(await lifeos.add(sent));
  assert.deepEqual(await openTitles(), ["Call Ann"]);

  const error = errorOf(await lifeos.add({ ...sent, title: "Call Ben" }));

  assert.ok(error.kind === "refused" && error.code === "conflict", JSON.stringify(error));
  assert.deepEqual(await openTitles(), ["Call Ann"]);
  valueOf(await lifeos.drop(sent.id));
});

test("the form and the server agree on how long a title may be", async () => {
  const longest = "🏔".repeat(200);
  assert.equal(titleProblem(longest), undefined);
  const { id } = valueOf(await lifeos.add(newAction(longest)));
  valueOf(await lifeos.drop(id));

  assert.ok(titleProblem(`${longest}x`));
  errorOf(await lifeos.add(newAction(`${longest}x`)));
});

test("an unknown Action is refused as not found", async () => {
  const error = errorOf(await lifeos.complete(randomUUID()));

  assert.ok(error.kind === "refused" && error.code === "not_found", JSON.stringify(error));
});

test("a stopped server is unreachable", async () => {
  await stopServer();

  assert.equal(errorOf(await lifeos.today()).kind, "unreachable");
  assert.equal(errorOf(await lifeos.add(newAction("Buy milk"))).kind, "unreachable");
});
