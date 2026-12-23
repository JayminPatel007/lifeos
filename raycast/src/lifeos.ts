/** Everything that the extension can ask of LifeOS, with one file of calls for each area. */

import { actionCalls } from "./calls/actions.ts";
import { runnerOf, type Cli } from "./cli.ts";

export type { Answer, LifeOsError, Titled } from "./cli.ts";
export { PRIORITIES, titleProblem, type NewAction, type OpenAction } from "./calls/actions.ts";

export type LifeOs = ReturnType<typeof lifeOsAt>;

export function lifeOsAt(cli: Cli) {
  const run = runnerOf(cli);
  return { ...actionCalls(run) };
}

export function fromPreferences({ instance, lifeosPath }: Preferences) {
  const isDevelopment = instance !== "production";
  return {
    isDevelopment,
    lifeos: lifeOsAt({ path: lifeosPath, server: [isDevelopment ? "--dev" : "--prod"] }),
  };
}
