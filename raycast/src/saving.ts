import { randomUUID } from "node:crypto";
import { useRef } from "react";
import { changedFields } from "./fields.ts";
import type { Answer, LifeOsError } from "./lifeos.ts";
import { change } from "./toasts.ts";

/** Adds something new from a form, and answers whether it was added. */
export function useCreate() {
  // One id for one submission, so that a retry adds it once. It stays when the
  // fields change after a try with no answer: that try may have landed, and a
  // new id would then add a second one and say nothing.
  const id = useRef(randomUUID());

  return async (title: string, run: (id: string) => Promise<Answer<unknown>>) => {
    const added = await change({
      title,
      run: () => run(id.current),
      done: "Added",
      failed: "Could not add it",
      explain: explainAdd,
    });
    if (added.ok || isConflict(added.error)) id.current = randomUUID();
    return added.ok;
  };
}

/** Saves the fields that a form changed, and answers whether the form is done. */
export async function saveEdit<T extends object>(
  title: string,
  before: T,
  after: T,
  run: (changes: Partial<T>) => Promise<Answer<unknown>>,
): Promise<boolean> {
  const changes = changedFields(before, after);
  if (Object.keys(changes).length === 0) return true;
  const saved = await change({
    title,
    run: () => run(changes),
    done: "Saved",
    failed: "Could not save it",
  });
  return saved.ok;
}

function isConflict(error: LifeOsError): boolean {
  return error.kind === "refused" && error.code === "conflict";
}

function explainAdd(error: LifeOsError): string {
  if (error.kind === "unreachable") {
    return "No answer, so it may have landed. Submit again, and it is added once.";
  }
  if (isConflict(error)) {
    return "An earlier try was added. Submit again to add this one too.";
  }
  return error.message;
}
