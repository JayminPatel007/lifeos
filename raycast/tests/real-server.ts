/**
 * The real `lifeos` and a real server, on a database of its own. Needs
 * `cargo build -p cli -p server` and the compose database.
 */
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { after } from "node:test";
import { lifeOsAt, type Answer } from "../src/lifeos.ts";

const root = join(import.meta.dirname, "..", "..");
const binaries = join(root, "target", "debug");

function sql(statements: string, on: string) {
  execFileSync(
    "docker",
    ["compose", "exec", "-T", "postgres", "psql", "-q", "-v", "ON_ERROR_STOP=1"].concat([
      "-U",
      "lifeos",
      "-d",
      on,
      "-c",
      statements,
    ]),
    { cwd: root },
  );
}

/** The day that the CLI takes for today, a Monday. */
export const TODAY = "2027-01-11";

/** It stops and leaves nothing when the tests end. */
export async function startLifeOs() {
  const database = `lifeos_test_${randomUUID().replaceAll("-", "")}`;
  sql(`CREATE DATABASE ${database}`, "lifeos");
  const server = spawn(
    join(binaries, "server"),
    ["serve", "--addr", "127.0.0.1:0", "--until-stdin-closes"],
    {
      env: { DATABASE_URL: `postgres://lifeos:lifeos@127.0.0.1:55432/${database}` },
      stdio: ["pipe", "pipe", "inherit"],
    },
  );
  // Away from what the user's own `lifeos` can take back.
  const undo = mkdtempSync(join(tmpdir(), "lifeos-undo-"));
  process.env.LIFEOS_UNDO_DIR = undo;
  const exited = new Promise((resolve) => server.once("exit", resolve));

  async function stopServer() {
    server.kill();
    await exited;
  }
  after(async () => {
    await stopServer();
    sql(`DROP DATABASE ${database} WITH (FORCE)`, "lifeos");
    rmSync(undo, { recursive: true });
  });

  async function address(): Promise<string> {
    for await (const line of createInterface({ input: server.stdout })) {
      if (line.startsWith("listening on ")) return line.slice("listening on ".length);
    }
    throw new Error("the server stopped before it listened");
  }

  const path = join(binaries, "lifeos");
  const flags = ["--server", await address(), "--today", TODAY];
  return {
    lifeos: lifeOsAt({ path, server: flags }),
    /** For what the extension itself cannot do. */
    cli: (...args: string[]) => execFileSync(path, [...flags, ...args], { encoding: "utf8" }),
    sql: (statements: string) => sql(statements, database),
    stopServer,
  };
}

export function valueOf<T>(answer: Answer<T>): T {
  assert.ok(answer.ok, JSON.stringify(answer));
  return answer.value;
}

export function errorOf(answer: Answer<unknown>) {
  assert.ok(!answer.ok, JSON.stringify(answer));
  return answer.error;
}
