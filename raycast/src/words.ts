import { WEEKDAYS, type RoutineDays } from "./lifeos.ts";

/** A word of the CLI as a label, such as "On Hold" for `on-hold`. */
export function label(word: string): string {
  return word
    .split("-")
    .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
    .join(" ");
}

/** "Day 1", or "Last day" for 31, because a shorter month has it on its last one. */
export function monthDayText(day: number): string {
  return day === 31 ? "Last day" : `Day ${day}`;
}

export function daysText({ days, month_day }: RoutineDays): string {
  if (month_day !== null) return `Every month, ${monthDayText(month_day).toLowerCase()}`;
  if (days.length === 0) return "Added by hand";
  if (days.length === WEEKDAYS.length) return "Every day";
  return days.map(label).join(" ");
}
