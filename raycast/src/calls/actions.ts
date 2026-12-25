import { z } from "zod";
import { isoDate, only, titled, type Answer, type Run } from "../cli.ts";

const TITLE_MAX_CHARS = 200;
const MAX_SUCCESS_ACTIONS = 3;

export const PRIORITIES = [
  "urgent",
  "scheduled",
  "p1",
  "p2",
  "p3",
  "p4",
  "quick",
  "reminder",
] as const;
export type Priority = (typeof PRIORITIES)[number];

const openAction = titled.extend({
  do_date: z.string(),
  time: z.string().nullable(),
  // An older LifeOS has none of these.
  note: z.string().default(""),
  person: titled.nullable().default(null),
  waiting_since: z.string().nullable().default(null),
  deadline: z.string().nullable().default(null),
  priority: z.enum(PRIORITIES),
  // None for an Action that waits.
  timing: z.enum(["backlog", "today"]).nullable(),
  starred: z.boolean(),
  project: titled.nullable(),
  routine: titled.nullable(),
  neurobit_id: z.string().nullable(),
  topic_ids: z.array(z.string()),
});

/** Which day an Action is on, and what became of it. */
export const actionPlace = z.object({
  state: z.enum(["open", "done", "dropped"]),
  do_date: z.string(),
  waiting_since: z.string().nullable().default(null),
  completed_on: z.string().nullable(),
  dropped_on: z.string().nullable(),
});

const listedAction = titled.extend({
  ...actionPlace.shape,
  time: z.string().nullable(),
  note: z.string().default(""),
  priority: z.enum(PRIORITIES),
});
const listedActions = only("actions", z.array(listedAction));

const action = only("action", titled);
const day = only("day", z.object({ success: z.array(titled) }));

export type OpenAction = z.infer<typeof openAction>;
export type ListedAction = z.infer<typeof listedAction>;
export type ActionPlace = z.infer<typeof actionPlace>;

export interface NewAction {
  /** The same id and fields, sent twice, add one Action. */
  id: string;
  title: string;
  doDate: Date;
  priority: string;
  projectId?: string;
}

export function actionCalls(run: Run) {
  const move = (id: string, to: string) => run(action, ["action", "move", id, "--to", to]);

  return {
    /** The open Actions of the Backlog and today, in the server's order. */
    today: () => run(only("open", z.array(openAction)), ["today"]),
    /** The same, and after them what waits for someone else, the longest wait first. */
    todayAndWaiting: () =>
      run(
        z
          .object({ open: z.array(openAction), waiting: z.array(openAction).default([]) })
          .transform(({ open, waiting }) => [...open, ...waiting]),
        ["today"],
      ),
    /** The open Actions of a Project by Do Date. The CLI also lists what ended today. */
    projectActions: (projectId: string) =>
      run(
        listedActions.transform((actions) => actions.filter(({ state }) => state === "open")),
        ["action", "list", "--project", projectId],
      ),
    /** The Action that a search found. The CLI lists every open one, and what ended on a day. */
    async action({ id, ...place }: { id: string } & ActionPlace): Promise<Answer<ListedAction>> {
      const day = place.completed_on ?? place.dropped_on ?? place.do_date;
      const listed = await run(listedActions, ["action", "list", "--from", day, "--to", day]);
      if (!listed.ok) return listed;
      const value = listed.value.find((action) => action.id === id);
      const message = "It changed elsewhere. Go back and search again.";
      return value
        ? { ok: true, value }
        : { ok: false, error: { kind: "refused", code: "not_found", message } };
    },
    activeProjects: () => run(only("projects", z.array(titled)), ["projects"]),
    add: ({ id, title, doDate, priority, projectId }: NewAction) =>
      run(action, [
        ...["action", "add", "--id", id, "--do", isoDate(doDate), "--priority", priority],
        ...(projectId ? ["--project", projectId] : []),
        // After this, a title that starts with `-` is not a flag.
        ...["--", title],
      ]),
    complete: (id: string) => run(action, ["action", "complete", id]),
    reopen: (id: string) => run(action, ["action", "reopen", id]),
    moveToTomorrow: (id: string) => move(id, "tomorrow"),
    move: (id: string, to: Date) => move(id, isoDate(to)),
    drop: (id: string) => run(action, ["action", "drop", id]),
    rename: (id: string, title: string) => run(action, ["action", "rename", id, "--", title]),
    setPriority: (id: string, priority: Priority) =>
      run(action, ["action", "priority", id, priority]),
    /** `time` is one that `timeProblem` takes, or empty for none. */
    setTime: (id: string, time: string) =>
      run(action, ["action", "time", id, ...(time ? ["--", time] : ["--no-time"])]),
    setProject: (id: string, projectId?: string) =>
      run(action, [
        "action",
        "link",
        id,
        ...(projectId ? ["--project", projectId] : ["--no-project"]),
      ]),
    setNeuroBit: (id: string, neurobitId?: string) =>
      run(action, ["action", "neurobit", id, neurobitId ?? "--no-neurobit"]),
    wait: (id: string) => run(action, ["action", "wait", id]),
    resume: (id: string) => run(action, ["action", "resume", id]),
    setTopics: (id: string, topicIds: string[]) =>
      run(action, [
        ...["action", "topics", id],
        ...(topicIds.length ? topicIds.flatMap((topic) => ["--topic", topic]) : ["--no-topics"]),
      ]),

    /** A star belongs to the Action's Do Date. */
    star: ({ id, do_date }: OpenAction) => run(day, ["day", "star", id, "--on", do_date]),
    unstar: ({ id, do_date }: OpenAction) => run(day, ["day", "unstar", id, "--on", do_date]),
    /**
     * Brings a Backlog Action to today with a star, as its star in the Mac app
     * does. A full day is refused before anything moves.
     */
    async starForToday(id: string): Promise<Answer<unknown>> {
      const today = await run(day, ["day", "show"]);
      if (!today.ok) return today;
      if (today.value.success.length >= MAX_SUCCESS_ACTIONS) {
        const message = `Today has ${MAX_SUCCESS_ACTIONS} success Actions, which is the most.`;
        return { ok: false, error: { kind: "refused", code: "refused", message } };
      }
      const moved = await move(id, "today");
      if (!moved.ok) return moved;
      const starred = await run(day, ["day", "star", id]);
      if (starred.ok) return starred;
      const message = `It moved to today, but its star failed. ${starred.error.message}`;
      return { ok: false, error: { ...starred.error, message } };
    },
  };
}

/** Why LifeOS would not take this title. The CLI buries it behind the title itself. */
export function titleProblem(title = ""): string | undefined {
  const length = [...title.trim()].length;
  if (length === 0) return "Title is required";
  if (length > TITLE_MAX_CHARS) return `Title is longer than ${TITLE_MAX_CHARS} characters`;
}

const HOURS_24 = /^([01]?\d|2[0-3])[:.][0-5]\d$/;
const HOURS_12 = /^(0?[1-9]|1[0-2])([:.][0-5]\d)?(am|a\.m\.|pm|p\.m\.)$/;

/** Takes what `lifeos` takes, which `docs/dates.md` lists. */
export function timeProblem(time = ""): string | undefined {
  const written = time.toLowerCase().replaceAll(" ", "");
  if (written && !HOURS_24.test(written) && !HOURS_12.test(written))
    return "Such as 15:30 or 3:30 pm";
}
