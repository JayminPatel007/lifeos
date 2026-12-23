import type { Answer, OpenAction } from "./lifeos.ts";

/** Raycast shows no more than these. */
const CARD_ITEMS = 12;

/** What the widget lists: starred Actions first, and otherwise the server's order. */
export function cardItems(open: OpenAction[]): OpenAction[] {
  return [...open.filter((a) => a.starred), ...open.filter((a) => !a.starred)].slice(0, CARD_ITEMS);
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

export function emptyState(
  answer: Answer<unknown>,
  isDevelopment: boolean,
  { title, subtitle, cannot }: EmptyWords,
): { title: string; subtitle: string } {
  if (answer.ok) {
    return { title, subtitle: isDevelopment ? "In the development data" : subtitle };
  }
  const { kind, message } = answer.error;
  switch (kind) {
    case "cli-not-found":
      return { title: "CLI not found", subtitle: message };
    case "unreachable":
      return { title: "LifeOS is not running", subtitle: message };
    case "refused":
    case "stale":
    case "unreadable":
    case "other":
      return { title: cannot, subtitle: message };
  }
}
