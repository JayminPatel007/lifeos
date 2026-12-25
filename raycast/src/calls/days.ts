import { z } from "zod";
import { longText, only, type Run } from "../cli.ts";

const reflection = only(
  "day",
  z
    .object({ reflection: z.string(), version: z.number() })
    .transform(({ reflection, version }) => ({ text: reflection, version })),
);

/** A `day` is a date such as `2027-01-11`. */
export function dayCalls(run: Run) {
  return {
    reflection: (day: string) => run(reflection, ["day", "show", day]),
    /** Saves only over `version`, and otherwise answers `stale`. */
    reflect: (day: string, text: string, version: number) => {
      const { args, stdin } = longText("reflection", text);
      return run(
        reflection,
        ["day", "reflect", "--on", day, "--if-version", String(version), ...args],
        { stdin },
      );
    },
  };
}
