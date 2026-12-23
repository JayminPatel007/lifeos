import { WEEKDAYS, type Routine } from "./lifeos.ts";

/** A word of the CLI as a label, such as "On Hold" for `on-hold`. */
export function label(word: string): string {
  return word
    .split("-")
    .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
    .join(" ");
}

export function daysText(days: Routine["days"]): string {
  if (days.length === 0) return "Added by hand";
  if (days.length === WEEKDAYS.length) return "Every day";
  return days.map(label).join(" ");
}
