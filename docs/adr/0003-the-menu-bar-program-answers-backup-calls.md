# The menu bar program answers backup calls, and only a person can confirm a restore

Date: 2026-12-26
Status: Accepted

## Context

The menu bar program of an installed LifeOS backs up the data and restores a backup. The command line, the command palette, and Raycast should be able to ask for both. During a restore the server is stopped, so it cannot answer. AI agents use the command line too, with the same rights as the owner.

A restore replaces everything entered since the backup. The program makes a backup of that first, but whoever does not notice the restore goes on with old data.

## Decision

**The menu bar program answers a gRPC service of its own**, `BackupService`, with the functions that its menu uses. The contract is in `proto/`, like the rest, and both languages generate their code from it.

**It listens on a socket file**, `~/Library/Application Support/LifeOS/sockets/<address of its server>.sock`. The folder has mode 0700 and the file 0600. The file gets its name only when it is ready, so there is no moment in which another user could open it.

**Every restore asks on the screen**, from the menu bar program, and **Cancel** is the default. No flag, environment variable, setting, or field of the contract skips the question or answers it, not even for tests. The callers do not ask a second one. Tests of a client use a made-up service, and live tests press the button in LifeOS Rehearsal.

This assumes that whoever restores sits at this Mac.

## Rejected options

- **A port on `127.0.0.1`**: every user account and every program on the Mac can connect to it, a web page can try to, and it needs a secret in a file. It was the fallback if the two gRPC libraries did not work over a socket file. They do.
- **The server answers, and tells the menu bar program**: it is stopped at the moment that matters.
- **`lifeos` runs `backup.sh` by itself**: it would need Docker, and the menu bar program would start the server in the middle of the restore.
- **A `--yes` flag, or a question in the terminal**: an agent can give the flag and answer the question. A switch for tests is the same flag with another name.
- **No restore from the command line**: Raycast runs `lifeos`, so it could not restore either.
- **The socket beside the backups**: a rehearsal would then have a file in the folder with the backups of prod.

## Consequences

- An agent can ask for a restore, and cannot finish one. An agent that controls the screen can still click the button. Nothing here stops that.
- A restore over SSH is not possible. `scripts/deploy.sh <version> <backup>` does it, because whoever runs that has the repository and means it.
- A caller waits for minutes. `lifeos` gives up after 10, and the restore goes on without it.
- While the menu bar program does not run, there is no backup by command, although the server may be up.
- Development has no such program, so it has no backups.
- Any program that runs as the owner can make backups. Each is a small file, and one is made at a time.
