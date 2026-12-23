import assert from "node:assert/strict";
import { test } from "node:test";
import { keepBoth, refresh, save, settle, takeNewer, type Draft } from "../src/draft.ts";
import type { Answer, LifeOsError, VersionedText } from "../src/lifeos.ts";

const stale: LifeOsError = { kind: "stale", message: "it changed" };
const unreachable: LifeOsError = { kind: "unreachable", message: "no answer" };

/** A text of LifeOS. `unanswered` saves land, and their answer is lost. */
function stored(text: string, version: number, unanswered = 0) {
  let now: VersionedText = { text, version };
  return {
    now: () => now,
    change: (text: string) => (now = { text, version: now.version + 1 }),
    source: {
      read: async (): Promise<Answer<VersionedText>> => ({ ok: true, value: now }),
      write: async (text: string, version: number): Promise<Answer<VersionedText>> => {
        if (version !== now.version) return { ok: false, error: stale };
        now = { text: text.trim(), version: version + 1 };
        return unanswered-- > 0 ? { ok: false, error: unreachable } : { ok: true, value: now };
      },
    },
  };
}

const typedOver = (base: VersionedText, typed: string): Draft => ({ typed, base });

test("a text opens as it is, and a save writes what is typed", async () => {
  const lifeos = stored("Slept well.", 3);
  const opened = refresh(undefined, lifeos.now());
  assert.equal(opened.typed, "Slept well.");

  const draft = { ...opened, typed: "Slept well. Ran." };
  const result = await save(draft, lifeos.source);

  assert.deepEqual(lifeos.now(), { text: "Slept well. Ran.", version: 4 });
  assert.deepEqual(settle(draft, result), { typed: "Slept well. Ran.", base: lifeos.now() });
});

test("a text that changed elsewhere stays, and so does what is typed", async () => {
  const lifeos = stored("Slept well.", 3);
  const draft = typedOver(lifeos.now(), "My words");
  lifeos.change("Their words");

  const result = await save(draft, lifeos.source);
  const after = settle(draft, result);

  assert.equal(result.ok, false);
  assert.deepEqual(lifeos.now(), { text: "Their words", version: 4 });
  assert.equal(after.typed, "My words");
  assert.deepEqual(after.newer, { text: "Their words", version: 4 });
});

test("saving again without a choice still does not overwrite", async () => {
  const lifeos = stored("Slept well.", 3);
  let draft = typedOver(lifeos.now(), "My words");
  lifeos.change("Their words");

  for (let i = 0; i < 2; i++) draft = settle(draft, await save(draft, lifeos.source));

  assert.equal(lifeos.now().text, "Their words");
  assert.equal(draft.typed, "My words");
});

test("the newer text can be loaded, or kept above what is typed", async () => {
  const lifeos = stored("Slept well.", 3);
  const newer = lifeos.change("Their words");

  assert.deepEqual(takeNewer(newer), { typed: "Their words", base: newer });

  const both = keepBoth("My words", newer);
  assert.equal(both.typed, "Their words\n\nMy words");
  assert.ok((await save(both, lifeos.source)).ok);
  assert.equal(lifeos.now().text, "Their words\n\nMy words");

  assert.equal(keepBoth("My words", { text: "", version: 5 }).typed, "My words");
});

test("a change of something else, such as a star, does not get in the way", async () => {
  const lifeos = stored("Slept well.", 3);
  const draft = typedOver(lifeos.now(), "My words");
  lifeos.change("Slept well.");

  const result = await save(draft, lifeos.source);

  assert.deepEqual(result, { ok: true, value: { text: "My words", version: 5 } });
});

test("a save whose answer was lost is saved by the next one, and written once", async () => {
  const lifeos = stored("", 0, 1);
  const draft = typedOver(lifeos.now(), "My words");

  const lost = await save(draft, lifeos.source);
  const again = await save(settle(draft, lost), lifeos.source);

  assert.ok(!lost.ok);
  assert.deepEqual(again, { ok: true, value: { text: "My words", version: 1 } });
});

test("what is typed during a save stays, over the saved version", async () => {
  const lifeos = stored("", 0);
  const draft = typedOver(lifeos.now(), "One");

  const result = await save(draft, lifeos.source);
  const after = settle({ ...draft, typed: "One, two" }, result);

  assert.deepEqual(after, { typed: "One, two", base: { text: "One", version: 1 } });
});

test("a reload shows the newer text only when nothing is typed", () => {
  const base = { text: "Old", version: 1 };
  const latest = { text: "New", version: 2 };

  assert.equal(refresh(typedOver(base, "Old"), latest).typed, "New");
  assert.deepEqual(refresh(typedOver(base, "Mine"), latest), {
    typed: "Mine",
    base,
    newer: latest,
  });
});

test("a read from before the last save changes nothing", () => {
  const draft = typedOver({ text: "Saved", version: 2 }, "Saved");

  assert.deepEqual(refresh(draft, { text: "Old", version: 1 }), draft);
});

test("a refusal gives its reason and keeps the draft", async () => {
  const draft = typedOver({ text: "", version: 0 }, "My words");
  const refused: LifeOsError = { kind: "refused", code: "refused", message: "it is complete" };

  const result = await save(draft, {
    read: async () => ({ ok: true, value: draft.base }),
    write: async () => ({ ok: false, error: refused }),
  });

  assert.deepEqual(result, { ok: false, error: refused });
  assert.deepEqual(settle(draft, result), draft);
});
