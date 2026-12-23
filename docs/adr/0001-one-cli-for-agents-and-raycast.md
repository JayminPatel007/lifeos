# Agents and Raycast reach LifeOS through one Rust CLI

Date: 2026-12-24
Status: Accepted

## Context

AI agents and Raycast should be able to read and change LifeOS. The agents are Claude Code, Codex, Cursor, and Gemini CLI, all with a shell on the same Mac. Raycast needs commands and a Root Search widget. A macOS desktop widget is wanted later.

The server speaks only gRPC, listens on loopback, and has no authentication. Prod holds real daily data. The Rust workspace already compiles the contract in `crates/proto`.

## Decision

Build one Rust CLI, `lifeos`, as a gRPC client of the server. Agents use it through an Agent Skill. The Raycast extension runs it with `--json`.

Every agent in scope has a shell, and a Raycast extension can [run a local program](https://developers.raycast.com/utilities/react-hooks/useexec), so one interface serves both. It ships inside `LifeOS.app`, so its version matches the server's.

The later desktop widget does not use the CLI. It is a Swift extension that reuses `LifeOSServer`.

This assumes that the extension is for the owner alone, that agents may write as well as read, and that agent access must not need Raycast Pro.

## Rejected options

- **An MCP server for agents and a CLI for Raycast**: a second interface to design, test, and register in each agent, and it reaches no agent in scope that the CLI does not. Context cost was not the reason: Claude Code [loads MCP tools on demand](https://code.claude.com/docs/en/mcp).
- **The Raycast extension as the hub, shared through Raycast's own MCP server**: that server [needs Raycast Pro](https://manual.raycast.com/ai/model-context-protocol), and its manual lists only Store extensions for sharing. It also adds a gRPC client in a third language.

## Consequences

- The JSON output is a second contract. Changing or removing a field breaks the Raycast extension and scripts.
- Apps without a shell, such as Claude Desktop chat and Raycast AI, cannot use LifeOS. Wanting them reopens this decision. The likely answer is a `lifeos mcp` subcommand in the same binary.
- Limits on what an agent may write depend on each agent's rules for shell commands. Agents that run unattended would reopen this decision.
- Each Raycast refresh starts a process. If the widget feels slow, Raycast gets a direct gRPC client and agents keep the CLI.
- Agents off this Mac need a remote server with authentication, which this does not provide.
