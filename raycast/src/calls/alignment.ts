import { z } from "zod";
import { only, titled, type Run } from "../cli.ts";

export const WEEKDAYS = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"] as const;

const goal = titled.extend({
  status: z.enum(["not-started", "active", "completed", "dropped"]),
  target: z.string(),
  /** The day it becomes active by itself, or did. */
  starts_on: z.string().nullable(),
  aspiration: titled,
});
const project = titled.extend({
  status: z.enum(["planned", "active", "on-hold", "completed", "dropped"]),
  target: z.string(),
});
const routine = titled.extend({
  status: z.enum(["active", "paused", "dropped"]),
  days: z.array(z.enum(WEEKDAYS)),
  /** The day of every month it comes instead, or the last one of a shorter month. */
  month_day: z.number().nullable(),
  /** The first day it can come by itself. */
  starts_on: z.string().nullable(),
});
const shownGoal = goal.extend({
  topics: z.array(titled),
  tracker: titled.nullable(),
  number_to_reach: z.string().nullable(),
  latest_value: z.object({ date: z.string(), value: z.string() }).nullable(),
  projects: z.array(project),
  routines: z.array(routine),
});

const shownAspiration = titled.extend({
  /** Over any number of lines, or empty. */
  why: z.string(),
  activity: z.enum(["active", "inactive"]),
  /** By target. */
  goals: z.array(goal.omit({ aspiration: true })),
});

export type Goal = z.infer<typeof goal>;
export type Project = z.infer<typeof project>;
export type Routine = z.infer<typeof routine>;
/** When a Routine comes by itself. One of the two at most is filled in. */
export type RoutineDays = Pick<Routine, "days" | "month_day">;
export type ShownAspiration = z.infer<typeof shownAspiration>;
export type ShownGoal = z.infer<typeof shownGoal>;

/** "Beta users, 8 of 20" with a number to reach, or the name of its Tracker. */
export function measure(goal: Pick<ShownGoal, "tracker" | "number_to_reach" | "latest_value">) {
  const { tracker, number_to_reach: reach, latest_value: latest } = goal;
  if (!tracker || reach === null) return tracker?.title;
  return `${tracker.title}, ${latest ? `${latest.value} of ${reach}` : `${reach} to reach`}`;
}

interface Change<Status> {
  title: string;
  to: Status;
}

/** What each status can become. The server decides, and a test holds this to it. */
export const GOAL_CHANGES: Record<Goal["status"], Change<Goal["status"]>[]> = {
  "not-started": [
    { title: "Start", to: "active" },
    { title: "Drop", to: "dropped" },
  ],
  active: [
    { title: "Complete", to: "completed" },
    { title: "Drop", to: "dropped" },
  ],
  completed: [{ title: "Reopen", to: "active" }],
  dropped: [{ title: "Reopen", to: "active" }],
};
export const PROJECT_CHANGES: Record<Project["status"], Change<Project["status"]>[]> = {
  planned: [
    { title: "Start", to: "active" },
    { title: "Put on Hold", to: "on-hold" },
    { title: "Drop", to: "dropped" },
  ],
  active: [
    { title: "Complete", to: "completed" },
    { title: "Put on Hold", to: "on-hold" },
    { title: "Drop", to: "dropped" },
  ],
  "on-hold": [
    { title: "Resume", to: "active" },
    { title: "Drop", to: "dropped" },
  ],
  completed: [{ title: "Reopen", to: "active" }],
  dropped: [{ title: "Reopen", to: "active" }],
};

/** The dates are YYYY-MM-DD. */
export interface GoalFields {
  title: string;
  aspirationId: string;
  target: string;
  /** `null` for a Goal that waits to be activated. */
  starts: string | null;
}
export type ProjectFields = Pick<GoalFields, "title" | "target">;
export interface RoutineFields {
  title: string;
  when: RoutineDays;
  /** The first day it can come, or `null` for now. */
  starts: string | null;
}

export function alignmentCalls(run: Run) {
  // A change answers with less than a list does, so its caller reads again.
  const changedGoal = only("goal", titled);
  const changedProject = only("project", titled);
  const changedRoutine = only("routine", titled);

  return {
    /** The page as Markdown, or empty. */
    guidingPrinciples: () =>
      run(
        only(
          "guiding_principles",
          z.object({ text: z.string() }).transform(({ text }) => text),
        ),
        ["principles", "show"],
      ),

    aspirations: () => run(only("aspirations", z.array(titled)), ["aspiration", "list"]),
    aspiration: (id: string) =>
      run(only("aspiration", shownAspiration), ["aspiration", "show", id]),

    /** By Life Aspiration, and then by target. */
    goals: () => run(only("goals", z.array(goal)), ["goal", "list"]),
    goal: (id: string) => run(only("goal", shownGoal), ["goal", "show", id]),
    /** The same id and fields, sent twice, add one. */
    addGoal: (id: string, { title, aspirationId, target, starts }: GoalFields) =>
      run(changedGoal, [
        ...["goal", "create", "--id", id, "--aspiration", aspirationId, "--target", target],
        ...flag("starts", starts ?? undefined),
        ...["--", title],
      ]),
    editGoal: (id: string, { title, aspirationId, target, starts }: Partial<GoalFields>) =>
      run(changedGoal, [
        ...["goal", "edit", id],
        ...flag("title", title),
        ...flag("aspiration", aspirationId),
        ...flag("target", target),
        ...startFlags(starts),
      ]),
    setGoalStatus: (id: string, status: Goal["status"]) =>
      run(changedGoal, ["goal", "status", id, status]),

    addProject: (id: string, goalId: string, { title, target }: ProjectFields) =>
      run(changedProject, [
        ...["project", "create", "--id", id, "--goal", goalId, "--target", target],
        ...["--", title],
      ]),
    editProject: (id: string, { title, target }: Partial<ProjectFields>) =>
      run(changedProject, [
        ...["project", "edit", id],
        ...flag("title", title),
        ...flag("target", target),
      ]),
    setProjectStatus: (id: string, status: Project["status"]) =>
      run(changedProject, ["project", "status", id, status]),

    /** One with no Goal is upkeep. */
    routines: () =>
      run(only("routines", z.array(routine.extend({ goal: titled.nullable() }))), [
        "routine",
        "list",
      ]),
    addRoutine: (id: string, goalId: string | undefined, { title, when, starts }: RoutineFields) =>
      run(changedRoutine, [
        ...["routine", "create", "--id", id],
        ...flag("goal", goalId),
        ...dayFlags(when),
        ...flag("starts", starts ?? undefined),
        ...["--", title],
      ]),
    editRoutine: (id: string, { title, when, starts }: Partial<RoutineFields>) =>
      run(changedRoutine, [
        ...["routine", "edit", id],
        ...flag("title", title),
        ...(when ? dayFlags(when) : []),
        ...startFlags(starts),
      ]),
    pauseRoutine: (id: string) => run(changedRoutine, ["routine", "pause", id]),
    resumeRoutine: (id: string) => run(changedRoutine, ["routine", "resume", id]),
    dropRoutine: (id: string) => run(changedRoutine, ["routine", "drop", id]),
    /** Adds nothing when the Routine is on today's list already. */
    addRoutineToday: (id: string) => run(only("action", titled), ["routine", "add-today", id]),
  };
}

/** One argument, so that a value that starts with `-` is not a flag. */
function flag(name: string, value?: string): string[] {
  return value === undefined ? [] : [`--${name}=${value}`];
}

/** For an edit, where nothing changes the start and `null` takes it away. */
function startFlags(starts?: string | null): string[] {
  return starts === null ? ["--no-start"] : flag("starts", starts);
}

function dayFlags({ days, month_day }: RoutineDays): string[] {
  if (month_day !== null) return [`--month-day=${month_day}`];
  return days.length ? [`--days=${days.join(",")}`] : ["--no-days"];
}
