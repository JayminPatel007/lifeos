/**
 * Runs the `lifeos` command line. The rest of the extension sees only the
 * answers below, never raw output or exit codes.
 */

import { execFile, type ExecFileException } from "node:child_process";
import { homedir } from "node:os";
import { z } from "zod";

const SCHEMA_VERSION = 1;
/** Every command that does not wait for the user or a backup gives up by itself after 4.5 s. */
const TIMEOUT_MS = 10_000;
const errorDocument = z.object({ error: z.object({ code: z.string(), message: z.string() }) });

/** `message` is for a person. For `refused`, it is what the server said. */
export type LifeOsError = { message: string } & (
  | { kind: "cli-not-found" }
  /** No answer. A change may have landed all the same. */
  | { kind: "unreachable" }
  | { kind: "refused"; code: "not_found" | "conflict" | "invalid" | "refused" }
  /** It changed after it was read, and nothing was saved. */
  | { kind: "stale" }
  /** The user said no on the screen, or nobody answered there. Nothing changed. */
  | { kind: "cancelled" }
  /** The program at the path does not speak this version of the CLI's JSON. */
  | { kind: "unreadable" }
  | { kind: "other" }
);

export type Answer<T> = { ok: true; value: T } | { ok: false; error: LifeOsError };

export interface RunOptions {
  /** A long text, with `--<field>-file -`. */
  stdin?: string;
  /** For a command that takes longer than the others. It has to be more than its own limit. */
  timeout?: number;
  /**
   * Ends `lifeos` when Raycast unloads the command. Raycast itself leaves it
   * running, and LifeOS then takes it for someone who still waits.
   */
  endsWithCommand?: boolean;
}

/** Runs `lifeos <args> --json`. */
export type Run = <T>(
  document: z.ZodType<T>,
  args: string[],
  options?: RunOptions,
) => Promise<Answer<T>>;

/** `server` holds the flags that choose the server, such as `--dev`. */
export interface Cli {
  path: string;
  server: readonly string[];
  timeout?: number;
}

export function runnerOf({ path, server, timeout: usual = TIMEOUT_MS }: Cli): Run {
  const file = path.replace(/^~(?=\/|$)/, homedir());
  return (document, args, { stdin, timeout = usual, endsWithCommand = false } = {}) =>
    new Promise((resolve) => {
      const child = execFile(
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
      if (endsWithCommand) {
        const end = () => child.kill();
        process.once("exit", end);
        child.once("exit", () => process.off("exit", end));
      }
      // A program that ends before it reads its stdin says why by its exit.
      child.stdin?.on("error", () => {});
      child.stdin?.end(stdin);
    });
}

/** An answer whose one key holds what the caller wants. */
export function only<K extends string, T>(key: K, value: z.ZodType<T>): z.ZodType<T> {
  return z.object({ [key]: value }).transform((document) => document[key] as T);
}

/** Every answer, or the first failure among them. */
export async function all<T extends readonly unknown[]>(
  ...asked: { [K in keyof T]: Promise<Answer<T[K]>> }
): Promise<Answer<T>> {
  const values: unknown[] = [];
  for (const answer of await Promise.all<Answer<unknown>>(asked)) {
    if (!answer.ok) return answer;
    values.push(answer.value);
  }
  return { ok: true, value: values as unknown as T };
}

/** A long text, with the version that a save over it has to name. */
export interface VersionedText {
  text: string;
  version: number;
}

/** The arguments and the stdin that set a long text. The CLI refuses an empty stdin. */
export function longText(field: string, text: string): { args: string[]; stdin?: string } {
  return text.trim() === ""
    ? { args: [`--${field}`, ""] }
    : { args: [`--${field}-file`, "-"], stdin: text };
}

export const titled = z.object({ id: z.string(), title: z.string() });
export type Titled = z.infer<typeof titled>;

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
    case "stale":
      return { kind: "stale", message };
    case "cancelled":
      return { kind: "cancelled", message };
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
export function isoDate(date: Date): string {
  const two = (n: number) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}

/** The start of the day in this Mac's time zone, which `isoDate` turns back. */
export function dateOf(iso: string): Date {
  return new Date(`${iso}T00:00`);
}
