import { z } from "zod";
import { only, type Run } from "../cli.ts";

const tracker = z.object({
  id: z.string(),
  name: z.string(),
  kind: z.enum(["number", "scale", "yes-no"]),
  unit: z.string().nullable(),
  archived: z.boolean(),
  /** The exact text that was recorded. As a JS number, some would change. */
  value_today: z.string().nullable(),
});

export type Tracker = z.infer<typeof tracker>;

const trackers = z
  .object({ date: z.string(), trackers: z.array(tracker) })
  .transform(({ date, trackers }) => ({ date, trackers: trackers.filter((t) => !t.archived) }));

const recorded = only("tracked_value", z.object({ value: z.string().nullable() }));

export function trackerCalls(run: Run) {
  return {
    /** Every active Tracker with its value of `date`, which is today. */
    trackers: () => run(trackers, ["tracker", "list"]),
    // Both name the day, so that a list opened before midnight changes the day it shows.
    record: (id: string, value: string, on: string) =>
      run(recorded, ["tracker", "record", id, "--on", on, "--", value]),
    clearValue: (id: string, on: string) => run(recorded, ["tracker", "clear", id, "--on", on]),
  };
}

/** A value as a person reads it, such as "7.5 h" or "4 of 5". */
export function valueText({ kind, unit, value_today: value }: Tracker): string | undefined {
  if (value === null) return undefined;
  switch (kind) {
    case "number":
      return unit ? `${value} ${unit}` : value;
    case "scale":
      return `${value} of 5`;
    case "yes-no":
      return value === "yes" ? "Yes" : "No";
  }
}
