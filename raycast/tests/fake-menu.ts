/**
 * A made-up menu bar program, on a socket file in a home folder of its own,
 * with the real `lifeos` in front of it. The real one asks a person before it
 * restores. Needs `cargo build -p cli`.
 */
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { createServer, type ServerHttp2Stream } from "node:http2";
import { dirname, join } from "node:path";
import { lifeOsAt } from "../src/lifeos.ts";

const ADDR = "127.0.0.1:6000";
const LIFEOS = join(import.meta.dirname, "..", "..", "target", "debug", "lifeos");
const FAILED_PRECONDITION = 9;

export interface MadeBackup {
  id: string;
  made_at: string;
  reason: string;
  bytes: number;
}

/** What the program answers. A string is a refusal. */
export interface Menu {
  backups: MadeBackup[];
  create: () => Promise<MadeBackup | string>;
  /** `undefined` is Cancel. `isGone` says whether the caller still waits. */
  restore: (id: string, isGone: () => boolean) => Promise<MadeBackup | undefined | string>;
}

export async function startMenu(menu: Menu) {
  // The path of a socket has at most 103 bytes, so not in the long TMPDIR.
  const home = mkdtempSync("/tmp/lifeos-");
  const name = ADDR.replace(":", "-");
  const socket = join(home, `Library/Application Support/LifeOS/sockets/${name}.sock`);
  mkdirSync(dirname(socket), { recursive: true });

  const server = createServer();
  server.on("stream", (stream, headers) => {
    const call = headers[":path"]?.split("/").at(-1);
    void bodyOf(stream).then(async (body) => {
      const reply = await answer(call, body, () => stream.destroyed);
      if (!stream.destroyed) send(stream, reply);
    });
  });
  await new Promise<void>((resolve) => server.listen(socket, resolve));

  async function answer(call: string | undefined, body: Buffer, isGone: () => boolean) {
    switch (call) {
      case "ListBackups":
        return Buffer.concat(menu.backups.map((backup) => field(1, message(backup))));
      case "CreateBackup": {
        const made = await menu.create();
        return typeof made === "string" ? made : field(1, message(made));
      }
      case "RestoreBackup": {
        // `id` is field 1. Its tag and its length are one byte each.
        const before = await menu.restore(body.subarray(2).toString(), isGone);
        if (before === undefined) return Buffer.from([1 << 3, 1]);
        return typeof before === "string" ? before : field(2, message(before));
      }
      default:
        throw new Error(`nobody expects ${call}`);
    }
  }

  return {
    home,
    path: LIFEOS,
    server: ["--server", ADDR],
    lifeos: lifeOsAt({ path: LIFEOS, server: ["--server", ADDR] }),
    stop() {
      server.close();
      rmSync(home, { recursive: true });
    },
  };
}

async function bodyOf(stream: ServerHttp2Stream): Promise<Buffer> {
  const chunks: Buffer[] = [];
  for await (const chunk of stream) chunks.push(chunk as Buffer);
  // After one byte for the compression and four for the length
  return Buffer.concat(chunks).subarray(5);
}

function send(stream: ServerHttp2Stream, reply: Buffer | string) {
  const head = { ":status": 200, "content-type": "application/grpc" };
  if (typeof reply === "string") {
    const status = {
      "grpc-status": FAILED_PRECONDITION,
      "grpc-message": encodeURIComponent(reply),
    };
    stream.respond({ ...head, ...status }, { endStream: true });
    return;
  }
  stream.respond(head, { waitForTrailers: true });
  stream.on("wantTrailers", () => stream.sendTrailers({ "grpc-status": 0 }));
  const length = Buffer.alloc(5);
  length.writeUInt32BE(reply.length, 1);
  stream.end(Buffer.concat([length, reply]));
}

function message({ id, made_at, reason, bytes }: MadeBackup): Buffer {
  return Buffer.concat([
    field(1, Buffer.from(id)),
    field(2, Buffer.from(made_at)),
    field(3, Buffer.from(reason)),
    Buffer.from([4 << 3]),
    varint(bytes),
  ]);
}

function field(number: number, value: Buffer): Buffer {
  return Buffer.concat([Buffer.from([(number << 3) | 2]), varint(value.length), value]);
}

function varint(value: number): Buffer {
  const bytes = [];
  for (; value > 127; value = Math.floor(value / 128)) bytes.push((value % 128) | 128);
  return Buffer.from([...bytes, value]);
}
