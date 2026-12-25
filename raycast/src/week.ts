import { failureState } from "./failure.ts";
import type {
  Answer,
  DuoCycle,
  LifeOsError,
  ReviewedDay,
  ReviewStep,
  TrackerRollup,
  WeeklyReview,
  WeekRollup,
} from "./lifeos.ts";
import { plain } from "./plain.ts";

const DUO_CYCLE_WEEKS = 8;

export const STEP_TITLES: Record<ReviewStep, string> = {
  pillars: "Reflect on your Pillars",
  "aspirations-without-goal": "Check Life Aspirations with no active Goal",
  "stalled-projects": "Check Projects with no next Action",
  "duo-cycle-priorities": "Review this DuoCycle's priorities",
  "plan-next-week": "Plan next week",
};

/** What the roll-up found for a step, for the steps that look for something. */
export function stepFinding(step: ReviewStep, rollup: WeekRollup): string | undefined {
  const missing = (count: number) => (rollup.asks_for_fixes ? String(count || "None") : undefined);
  switch (step) {
    case "aspirations-without-goal":
      return missing(rollup.aspirations_without_goal);
    case "stalled-projects":
      return missing(rollup.stalled_projects);
    case "duo-cycle-priorities":
      return rollup.duo_cycle ? weekOfCycle(rollup.duo_cycle.week) : "No DuoCycle";
    case "pillars":
    case "plan-next-week":
      return undefined;
  }
}

export function weekOfCycle(week: number): string {
  return `Week ${week} of ${DUO_CYCLE_WEEKS}`;
}

/** What to know before you complete the review. */
export function completeWarning({ steps }: WeeklyReview): string {
  const open = steps.filter((step) => !step.done).length;
  const left =
    open === 0 ? "" : open === 1 ? "1 step is still open. " : `${open} steps are still open. `;
  return `${left}A complete review is read-only until you reopen it.`;
}

/** "7.5 on average, 5 days", with the average as LifeOS wrote it. */
export function trackerSummary({ average, yes_days, days_recorded }: TrackerRollup): string {
  if (days_recorded === 0) return "Not recorded";
  const days = days_recorded === 1 ? "1 day" : `${days_recorded} days`;
  return yes_days === null ? `${average} on average, ${days}` : `Yes on ${yes_days} of ${days}`;
}

export function daySummary({ actions_completed }: ReviewedDay): string {
  return actions_completed === 1 ? "1 Action completed" : `${actions_completed} Actions completed`;
}

export function dayMarkdown(day: ReviewedDay): string {
  const section = (title: string, lines: string[]) =>
    lines.length ? [`## ${title}`, lines.map((line) => `- ${line}`).join("\n")] : [];
  return [
    daySummary(day),
    ...section(
      "Success Actions",
      day.success.map(({ title, done }) => `${plain(title)} (${done ? "done" : "not done"})`),
    ),
    ...section(
      "Trackers",
      day.values.map(({ tracker, value }) => `${plain(tracker.title)}: ${plain(value)}`),
    ),
    "## Reflection",
    plain(day.reflection) || "No reflection.",
  ].join("\n\n");
}

const isNotFound = (error: LifeOsError) => error.kind === "refused" && error.code === "not_found";

/** What to say when there is no DuoCycle to show. */
export function noCycleState(
  answer: Answer<DuoCycle>,
): { title: string; subtitle: string } | undefined {
  if (answer.ok) return undefined;
  return isNotFound(answer.error)
    ? { title: "No DuoCycle now", subtitle: "Start one in the LifeOS app" }
    : failureState(answer.error, "Cannot show the DuoCycle");
}
