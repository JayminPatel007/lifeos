import type { Answer, OpenAction } from "./lifeos.ts";

/** Raycast shows no more than these. */
const CARD_ITEMS = 12;

/** What the widget lists: starred Actions first, and otherwise the server's order. */
export function cardItems(open: OpenAction[]): OpenAction[] {
  return [...open.filter((a) => a.starred), ...open.filter((a) => !a.starred)].slice(0, CARD_ITEMS);
}

/** What to say when there is no Action to show. */
export function emptyState(
  today: Answer<OpenAction[]>,
  isDevelopment: boolean,
): { title: string; subtitle: string } {
  if (today.ok) {
    return {
      title: "Nothing left today",
      subtitle: isDevelopment ? "In the development data" : "The Backlog is empty too",
    };
  }
  const { kind, message } = today.error;
  switch (kind) {
    case "cli-not-found":
      return { title: "CLI not found", subtitle: message };
    case "unreachable":
      return { title: "LifeOS is not running", subtitle: message };
    case "refused":
    case "stale":
    case "unreadable":
    case "other":
      return { title: "Cannot show today", subtitle: message };
  }
}
