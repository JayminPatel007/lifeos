/** Everything that the extension can ask of LifeOS, with one file of calls for each area. */

import { actionCalls } from "./calls/actions.ts";
import { alignmentCalls } from "./calls/alignment.ts";
import { backupCalls } from "./calls/backups.ts";
import { cycleCalls } from "./calls/cycles.ts";
import { dayCalls } from "./calls/days.ts";
import { knowledgeCalls } from "./calls/knowledge.ts";
import { trackerCalls } from "./calls/trackers.ts";
import { runnerOf, type Cli } from "./cli.ts";

export { all } from "./cli.ts";
export type { Answer, LifeOsError, Titled, VersionedText } from "./cli.ts";
export {
  PRIORITIES,
  timeProblem,
  titleProblem,
  type ActionPlace,
  type ListedAction,
  type NewAction,
  type OpenAction,
} from "./calls/actions.ts";
export {
  GOAL_CHANGES,
  measure,
  PROJECT_CHANGES,
  WEEKDAYS,
  type Goal,
  type Project,
  type Routine,
  type RoutineDays,
  type ShownAspiration,
  type ShownGoal,
} from "./calls/alignment.ts";
export type { Backup } from "./calls/backups.ts";
export type * from "./calls/cycles.ts";
export { MEDIA_STAGES, NEUROBIT_KINDS } from "./calls/knowledge.ts";
export type * from "./calls/knowledge.ts";
export { valueText, type Tracker } from "./calls/trackers.ts";

export type LifeOs = ReturnType<typeof lifeOsAt>;

export function lifeOsAt(cli: Cli) {
  const run = runnerOf(cli);
  return {
    ...actionCalls(run),
    ...alignmentCalls(run),
    ...dayCalls(run),
    ...cycleCalls(run),
    ...backupCalls(run),
    ...knowledgeCalls(run),
    ...trackerCalls(run),
  };
}

export function fromPreferences({ instance, lifeosPath }: Preferences) {
  const isDevelopment = instance !== "production";
  return {
    isDevelopment,
    lifeos: lifeOsAt({ path: lifeosPath, server: [isDevelopment ? "--dev" : "--prod"] }),
  };
}
