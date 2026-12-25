import { failureState } from "./failure.ts";
import type { Answer, OpenAction } from "./lifeos.ts";

/** Raycast shows no more than these. */
const CARD_ITEMS = 12;

/**
 * What the widget lists: starred Actions first, and otherwise the server's order.
 * Of those that are starred for today, the ones with a time come first, by time.
 */
export function cardItems(open: OpenAction[]): OpenAction[] {
  const isTimed = (a: OpenAction) => a.starred && a.timing === "today" && a.time !== null;
  return [
    ...open.filter(isTimed).sort((a, b) => a.time!.localeCompare(b.time!)),
    ...open.filter((a) => a.starred && !isTimed(a)),
    ...open.filter((a) => !a.starred),
  ].slice(0, CARD_ITEMS);
}

/** What a screen says when it has nothing to show, and `cannot` when it does not know. */
export interface EmptyWords {
  title: string;
  subtitle: string;
  cannot: string;
}

export const EMPTY_TODAY: EmptyWords = {
  title: "Nothing left today",
  subtitle: "The Backlog is empty too",
  cannot: "Cannot show today",
};

export const EMPTY_TRACKERS: EmptyWords = {
  title: "No active Trackers",
  subtitle: "Add one in the LifeOS app",
  cannot: "Cannot show the Trackers",
};

export function emptyState(
  answer: Answer<unknown>,
  isDevelopment: boolean,
  { title, subtitle, cannot }: EmptyWords,
): { title: string; subtitle: string } {
  if (answer.ok) {
    return { title, subtitle: isDevelopment ? "In the development data" : subtitle };
  }
  return failureState(answer.error, cannot);
}
