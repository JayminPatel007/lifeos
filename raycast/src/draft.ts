/** A text that is being typed, and what to do when it changed elsewhere meanwhile. */

import type { Answer, LifeOsError, VersionedText } from "./lifeos.ts";

const SAVE_TRIES = 3;

export interface Draft {
  typed: string;
  /** What is typed over. A save names its version. */
  base: VersionedText;
  /** What LifeOS has now, when someone else changed the same text. */
  newer?: VersionedText;
}

export interface TextSource {
  read: () => Promise<Answer<VersionedText>>;
  /** Saves only over `version`, and otherwise answers `stale`. */
  write: (text: string, version: number) => Promise<Answer<VersionedText>>;
}

/** `newer` is there when the save failed because the text itself changed elsewhere. */
export type SaveResult =
  { ok: true; value: VersionedText } | { ok: false; error: LifeOsError; newer?: VersionedText };

/** LifeOS trims a text, so that spaces around it are no change. */
const isSame = (one: string, other: string) => one.trim() === other.trim();

const isUnsaved = ({ typed, base }: Draft) => !isSame(typed, base.text);

/**
 * Takes in what LifeOS has now, and never gives up what is typed. A newer
 * version can have the same text, because a star or a checked step counts too.
 * The draft then moves onto that version, and a save overwrites nobody's text.
 */
export function refresh(draft: Draft | undefined, latest: VersionedText): Draft {
  if (!draft) return takeNewer(latest);
  const { typed, base } = draft;
  // A read that began before a save can end after it.
  if (latest.version < base.version) return draft;
  if (!isUnsaved(draft)) return takeNewer(latest);
  return isSame(latest.text, base.text) || isSame(latest.text, typed)
    ? { typed, base: latest }
    : { typed, base, newer: latest };
}

/** Saves what is typed, and never over a text that the draft was not typed over. */
export async function save(draft: Draft, { read, write }: TextSource): Promise<SaveResult> {
  let current = draft;
  for (let tries = 1; isUnsaved(current); tries++) {
    const answer = await write(current.typed, current.base.version);
    if (answer.ok || answer.error.kind !== "stale" || tries === SAVE_TRIES) return answer;
    const latest = await read();
    if (!latest.ok) return latest;
    current = refresh(current, latest.value);
    if (current.newer) return { ...answer, newer: current.newer };
  }
  return { ok: true, value: current.base };
}

/** The draft after a save. What was typed during the save stays. */
export function settle(draft: Draft, result: SaveResult): Draft {
  if (result.ok) return { typed: draft.typed, base: result.value };
  return result.newer ? { ...draft, newer: result.newer } : draft;
}

/** Starts from the newer text, without anything that was typed. */
export function takeNewer(newer: VersionedText): Draft {
  return { typed: newer.text, base: newer };
}

/** Puts what is typed after the newer text, to make one of the two by hand. */
export function keepBoth(typed: string, newer: VersionedText): Draft {
  return { typed: [newer.text, typed].filter((text) => text.trim()).join("\n\n"), base: newer };
}
