import { isoDate } from "./cli.ts";

/** A date such as `2027-01-11` in words: "Mon 11 Jan". */
export function dayInWords(iso: string): string {
  return format(iso, { weekday: "short", day: "numeric", month: "short" });
}

/** A date such as `2027-01-11` without its weekday: "11 Jan 2027". */
export function dateInWords(iso: string): string {
  return format(iso, { day: "numeric", month: "short", year: "numeric" });
}

/** The date of the day `weeks` before the one that `day` is on. */
export function weeksBefore(day: Date, weeks: number): string {
  return isoDate(new Date(day.getFullYear(), day.getMonth(), day.getDate() - 7 * weeks));
}

function format(iso: string, options: Intl.DateTimeFormatOptions): string {
  const parts = new Intl.DateTimeFormat("en-GB", { ...options, timeZone: "UTC" });
  return parts.format(new Date(`${iso}T00:00:00Z`)).replace(",", "");
}
