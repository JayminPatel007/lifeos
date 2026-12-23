import type { Answer, OpenAction } from "./lifeos.ts";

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
    case "unreadable":
    case "other":
      return { title: "Cannot show today", subtitle: message };
  }
}
