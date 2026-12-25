import { isoDate } from "./cli.ts";
import { dayInWords } from "./dates.ts";
import { WEEKDAYS, type Backup, type RoutineDays } from "./lifeos.ts";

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

/** As the menu bar icon has it: "Fri 26 Dec, 09:12", or "Fri 26 Dec 2025, 09:12" in another year. */
export function backupTime({ made_at }: Backup, now = new Date()): string {
  // The time on the clock of the Mac that made it
  const [day = "", clock = ""] = made_at.split("T");
  const year = day.slice(0, 4);
  const inYear = year === isoDate(now).slice(0, 4) ? "" : ` ${year}`;
  return `${dayInWords(day)}${inYear}, ${clock.slice(0, 5)}`;
}

/** Such as "Daily" or "Before 1.7.0" */
export function backupReason({ reason }: Backup): string {
  if (reason === "before-restore") return "Before a restore";
  return label(reason.replace(/^before-/, "before "));
}
