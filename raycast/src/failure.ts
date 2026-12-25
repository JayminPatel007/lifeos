import type { LifeOsError } from "./lifeos.ts";

/** What a screen or a card says in place of what it could not read. */
export function failureState(
  { kind, message }: LifeOsError,
  cannot: string,
): { title: string; subtitle: string } {
  switch (kind) {
    case "cli-not-found":
      return { title: "CLI not found", subtitle: message };
    case "unreachable":
      return { title: "LifeOS is not running", subtitle: message };
    case "refused":
    case "stale":
    case "cancelled":
    case "unreadable":
    case "other":
      return { title: cannot, subtitle: message };
  }
}
