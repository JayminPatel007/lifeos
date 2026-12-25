import { z } from "zod";
import { longText, only, titled, type Answer, type Run } from "../cli.ts";

const priority = z.object({
  number: z.number(),
  title: z.string(),
  goal: titled.nullable(),
  achieved: z.boolean(),
});

const duoCycle = only(
  "duo_cycle",
  z.object({
    id: z.string(),
    start: z.string(),
    end: z.string(),
    week: z.number(),
    priorities: z.array(priority),
  }),
);

const REVIEW_STEPS = [
  "pillars",
  "aspirations-without-goal",
  "stalled-projects",
  "duo-cycle-priorities",
  "plan-next-week",
] as const;

const review = z.object({
  /** Its Monday. */
  week: z.string(),
  steps: z.array(z.object({ step: z.enum(REVIEW_STEPS), done: z.boolean() })),
  notes: z.string(),
  completed: z.boolean(),
  version: z.number(),
});

const reviewedDay = z.object({
  date: z.string(),
  actions_completed: z.number(),
  success: z.array(titled.extend({ done: z.boolean() })),
  reflection: z.string(),
  /** Each value is exact text. */
  values: z.array(z.object({ tracker: titled, value: z.string() })),
});

const rollup = z.object({
  days: z.array(reviewedDay),
  asks_for_fixes: z.boolean().default(true),
  aspirations_without_goal: z.number(),
  unserved_aspirations: z.array(titled),
  stalled_projects: z.number(),
  projects_without_action: z.array(titled),
  duo_cycle: z.object({ week: z.number() }).nullable(),
  trackers: z.array(
    z.object({
      tracker: titled,
      days_recorded: z.number(),
      average: z.string().nullable(),
      yes_days: z.number().nullable(),
    }),
  ),
});

const annualReview = only(
  "annual_review",
  z.object({ highlights: z.string(), lessons: z.string(), next_focus: z.string() }),
);

const changedReview = only("weekly_review", review);
const notes = changedReview.transform(({ notes, version }) => ({ text: notes, version }));
const cycleNotes = only(
  "duo_cycle_review",
  z.object({ notes: z.string(), version: z.number() }),
).transform(({ notes, version }) => ({ text: notes, version }));
const reviewedWeek = z
  .object({ weekly_review: review, rollup })
  .transform(({ weekly_review, rollup }) => ({ review: weekly_review, rollup }));

export type DuoPriority = z.infer<typeof priority>;
export type DuoCycle = z.infer<typeof duoCycle>;
export type ReviewStep = (typeof REVIEW_STEPS)[number];
export type WeeklyReview = z.infer<typeof review>;
export type AnnualReview = z.infer<typeof annualReview>;
export type ReviewedDay = z.infer<typeof reviewedDay>;
export type ReviewedWeek = z.infer<typeof reviewedWeek>;
export type WeekRollup = z.infer<typeof rollup>;
export type TrackerRollup = WeekRollup["trackers"][number];

/** A `week` is any date of it, such as `2027-01-11`. */
export function cycleCalls(run: Run) {
  const currentDuoCycle = () => run(duoCycle, ["duo-cycle", "show"]);

  return {
    /** The DuoCycle that holds today. With none, it is refused as `not_found`. */
    currentDuoCycle,

    /**
     * Marks the priority that was shown. The CLI takes only its number, which
     * can mean another one after a change elsewhere, so this looks first.
     */
    async markAchieved(
      cycleId: string,
      { number, title }: DuoPriority,
      achieved: boolean,
    ): Promise<Answer<DuoCycle>> {
      const now = await currentDuoCycle();
      if (!now.ok) return now;
      const there = now.value.priorities.find((priority) => priority.number === number);
      if (now.value.id !== cycleId || there?.title !== title) {
        const message = "The priorities changed elsewhere, so nothing was saved.";
        return { ok: false, error: { kind: "stale", message } };
      }
      const verb = achieved ? "achieve" : "unachieve";
      return run(duoCycle, ["duo-cycle", "priority", verb, String(number)]);
    },

    weeklyReview: (week: string) => run(reviewedWeek, ["weekly-review", "show", "--week", week]),
    checkStep: (week: string, step: ReviewStep, done: boolean) =>
      run(changedReview, ["weekly-review", done ? "check" : "uncheck", step, "--week", week]),
    reviewNotes: (week: string) => run(notes, ["weekly-review", "show", "--week", week]),
    /** `on` is any date of a DuoCycle that is over. */
    duoCycleNotes: (on: string) => run(cycleNotes, ["duo-cycle", "review", "show", "--on", on]),
    /** Saves only over `version`, and otherwise answers `stale`. */
    writeReviewNotes: (week: string, text: string, version: number) => {
      const { args, stdin } = longText("notes", text);
      return run(
        notes,
        ["weekly-review", "edit", "--week", week, "--if-version", String(version), ...args],
        { stdin },
      );
    },
    annualReview: (year: string) => run(annualReview, ["annual-review", "show", year]),
    completeReview: ({ week, version }: WeeklyReview) =>
      run(changedReview, [
        ...["weekly-review", "complete", "--week", week, "--if-version", String(version)],
      ]),
    reopenReview: ({ week, version }: WeeklyReview) =>
      run(changedReview, [
        ...["weekly-review", "reopen", "--week", week, "--if-version", String(version)],
      ]),
  };
}
