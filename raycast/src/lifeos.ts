/**
 * Everything the extension knows about the `lifeos` command line. The rest
 * sees only the types and functions below, never raw output or exit codes.
 */

import { execFile, type ExecFileException } from "node:child_process";
import { homedir } from "node:os";
import { z } from "zod";

const SCHEMA_VERSION = 1;
/** The slowest command gives up by itself after 4.5 s. */
const TIMEOUT_MS = 10_000;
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

const titled = z.object({ id: z.string(), title: z.string() });
const openAction = titled.extend({
  do_date: z.string(),
  time: z.string().nullable(),
  priority: z.enum(PRIORITIES),
  timing: z.enum(["backlog", "today"]),
  starred: z.boolean(),
  project: titled.nullable(),
  routine: titled.nullable(),
});

const todayDocument = z.object({ open: z.array(openAction) }).transform(({ open }) => open);
const projectsDocument = z
  .object({ projects: z.array(titled) })
  .transform(({ projects }) => projects);
const changeDocument = z.object({ action: titled }).transform(({ action }) => action);
const errorDocument = z.object({ error: z.object({ code: z.string(), message: z.string() }) });

export type Titled = z.infer<typeof titled>;
export type OpenAction = z.infer<typeof openAction>;

/** `message` is for a person. For `refused`, it is what the server said. */
export type LifeOsError = { message: string } & (
  | { kind: "cli-not-found" }
  /** No answer. A change may have landed all the same. */
  | { kind: "unreachable" }
  | { kind: "refused"; code: "not_found" | "conflict" | "invalid" | "refused" }
  /** The program at the path does not speak this version of the CLI's JSON. */
  | { kind: "unreadable" }
  | { kind: "other" }
);

export type Answer<T> = { ok: true; value: T } | { ok: false; error: LifeOsError };

export interface NewAction {
  /** The same id and fields, sent twice, add one Action. */
  id: string;
  title: string;
  doDate: Date;
  priority: string;
  projectId?: string;
}

export type LifeOs = ReturnType<typeof lifeOsAt>;

export function fromPreferences({ instance, lifeosPath }: Preferences) {
  const isDevelopment = instance !== "production";
  return {
    isDevelopment,
    lifeos: lifeOsAt({ path: lifeosPath, server: [isDevelopment ? "--dev" : "--prod"] }),
  };
}

/** `server` holds the flags that choose the server, such as `--dev`. */
export function lifeOsAt({
  path,
  server,
  timeout = TIMEOUT_MS,
}: {
  path: string;
  server: readonly string[];
  timeout?: number;
}) {
  const file = path.replace(/^~(?=\/|$)/, homedir());

  function run<T>(document: z.ZodType<T>, args: string[]): Promise<Answer<T>> {
    return new Promise((resolve) => {
      execFile(
        file,
        [...server, "--json", ...args],
        { timeout, maxBuffer: Infinity },
        (error, stdout, stderr) =>
          resolve(
            error
              ? { ok: false, error: failure(error, stderr, file) }
              : readDocument(document, stdout),
          ),
      );
    });
  }

  return {
    /** The open Actions of the Backlog and today, in the server's order. */
    today: () => run(todayDocument, ["today"]),
    activeProjects: () => run(projectsDocument, ["projects"]),
    add: ({ id, title, doDate, priority, projectId }: NewAction) =>
      run(changeDocument, [
        ...["action", "add", "--id", id, "--do", isoDate(doDate), "--priority", priority],
        ...(projectId ? ["--project", projectId] : []),
        // After this, a title that starts with `-` is not a flag.
        ...["--", title],
      ]),
    complete: (id: string) => run(changeDocument, ["action", "complete", id]),
    reopen: (id: string) => run(changeDocument, ["action", "reopen", id]),
    moveToTomorrow: (id: string) => run(changeDocument, ["action", "move", id, "--to", "tomorrow"]),
    drop: (id: string) => run(changeDocument, ["action", "drop", id]),
  };
}

/** Why LifeOS would not take this title. The CLI buries it behind the title itself. */
export function titleProblem(title = ""): string | undefined {
  const length = [...title.trim()].length;
  if (length === 0) return "Title is required";
  if (length > TITLE_MAX_CHARS) return `Title is longer than ${TITLE_MAX_CHARS} characters`;
}

function readDocument<T>(document: z.ZodType<T>, stdout: string): Answer<T> {
  const json = parseJson(stdout);
  const versioned = z.object({ schema_version: z.number() }).safeParse(json);
  if (versioned.success && versioned.data.schema_version !== SCHEMA_VERSION) {
    const { schema_version } = versioned.data;
    return unreadable(
      `The lifeos command writes version ${schema_version} of its answers, and this extension ` +
        `reads version ${SCHEMA_VERSION}. Update the older of the two.`,
    );
  }
  const read = document.safeParse(json);
  if (!versioned.success || !read.success) {
    return unreadable("The lifeos command gave an answer that this extension cannot read.");
  }
  return { ok: true, value: read.data };
}

function unreadable(message: string): { ok: false; error: LifeOsError } {
  return { ok: false, error: { kind: "unreadable", message } };
}

function failure(error: ExecFileException, stderr: string, file: string): LifeOsError {
  if (error.killed) return { kind: "unreachable", message: "LifeOS did not answer in time." };
  if (error.code === "ENOENT" || error.code === "EACCES" || error.code === "ENOTDIR") {
    return {
      kind: "cli-not-found",
      message: `There is no lifeos command at ${file}. Install LifeOS, or set the path in the extension's settings.`,
    };
  }
  const read = errorDocument.safeParse(parseJson(stderr));
  if (!read.success) {
    return typeof error.code === "string"
      ? { kind: "other", message: error.message }
      : { kind: "unreadable", message: `The program at ${file} failed, and did not say why.` };
  }
  const { code, message } = read.data.error;
  switch (code) {
    case "unreachable":
      return { kind: "unreachable", message };
    case "not_found":
    case "conflict":
    case "invalid":
    case "refused":
      return { kind: "refused", code, message };
    default:
      return { kind: "other", message };
  }
}

function parseJson(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

/** The day in this Mac's time zone, which is the day that a date picker shows. */
function isoDate(date: Date): string {
  const two = (n: number) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}
