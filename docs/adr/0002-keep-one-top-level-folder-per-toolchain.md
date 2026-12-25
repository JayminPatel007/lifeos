# The repository keeps one top-level folder per toolchain

Date: 2026-12-25
Status: Accepted

## Context

The repository holds a Rust workspace in `crates/`, a Swift package in `mac/`, and an npm project in `raycast/`, around one gRPC contract in `proto/`. Nothing about the layout hurt. The owner wanted it tidy, and expects another app within 6 to 12 months.

The one leftover was the egui client, `crates/client`, with its scenarios in `crates/e2e`. The Swift app had replaced it.

## Decision

Keep the top level as it is, with one toolchain in each folder, and prune it:

- Remove the egui client and its scenarios. The Mac scenarios, the server tests, and the domain tests cover the same rules.
- Keep `crates/` flat, as [Cargo advises](https://doc.rust-lang.org/cargo/reference/workspaces.html).
- Keep finished plans in `docs/archive/`.
- Rename `mac/` to `apple/` in the change that starts an iPhone or iPad app, and not before. Both apps then share `LifeOSDomain` and `LifeOSServer`. One Swift package can [declare both platforms](https://github.com/swiftlang/swift-package-manager/blob/main/Sources/Runtimes/PackageDescription/PackageDescription.docc/PackageDescription.md).

This assumes that the next app is for iPhone or iPad.

## Rejected options

- **Regroup into `apps/` and `libs/`**: it mixes Cargo and SwiftPM projects in both folders, splits the Swift package, and changes most paths, without fixing a problem that anyone has.
- **Remove egui and decide nothing else**: an iPhone app would then depend on a folder named `mac/`.

## Consequences

- The top level does not say which folders are apps and which are libraries. The layout section of the README does.
- `raycast/src` stays mostly flat, because Raycast [maps each command to a file directly in it](https://developers.raycast.com/information/file-structure).
- An iPhone cannot reach the server yet: it listens on loopback, in plaintext, with no authentication. That needs a decision of its own before the app.
- `LifeOSDomain` compiles for iOS unchanged. `LifeOSUI` does not, because it imports AppKit.
- A web app in place of an iPhone app leaves `mac/` as it is and adds `web/`. One build tool for every language would reopen the decision.
