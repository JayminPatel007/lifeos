import { z } from "zod";
import { isoDate, only, titled, type Run } from "../cli.ts";

const TITLE_MAX_CHARS = 200;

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

const openAction = titled.extend({
  do_date: z.string(),
  time: z.string().nullable(),
  priority: z.enum(PRIORITIES),
  timing: z.enum(["backlog", "today"]),
  starred: z.boolean(),
  project: titled.nullable(),
  routine: titled.nullable(),
});

const action = only("action", titled);

export type OpenAction = z.infer<typeof openAction>;

export interface NewAction {
  /** The same id and fields, sent twice, add one Action. */
  id: string;
  title: string;
  doDate: Date;
  priority: string;
  projectId?: string;
}

export function actionCalls(run: Run) {
  return {
    /** The open Actions of the Backlog and today, in the server's order. */
    today: () => run(only("open", z.array(openAction)), ["today"]),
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
    moveToTomorrow: (id: string) => run(action, ["action", "move", id, "--to", "tomorrow"]),
    drop: (id: string) => run(action, ["action", "drop", id]),
  };
}

/** Why LifeOS would not take this title. The CLI buries it behind the title itself. */
export function titleProblem(title = ""): string | undefined {
  const length = [...title.trim()].length;
  if (length === 0) return "Title is required";
  if (length > TITLE_MAX_CHARS) return `Title is longer than ${TITLE_MAX_CHARS} characters`;
}
