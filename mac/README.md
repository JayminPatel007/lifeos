# LifeOS for Mac

The Swift client, which will replace `crates/client`. It has every screen of [`docs/design.md`](../docs/design.md), and [`docs/swift-plan.md`](../docs/swift-plan.md) says what is left of the move.

| Target | Holds |
| --- | --- |
| `LifeOSDomain` | The rules, with no UI and no network |
| `LifeOSServer` | The gRPC client. `lifeos` links to `proto/lifeos`, and the build generates the messages from it |
| `LifeOSUI` | The screens, colors and fonts |
| `LifeOS` | The app |
| `ServerSupervision` | The rules that keep an installed server running |
| `ServerMenu` | The menu bar icon that runs the server of an installed app. See [`docs/releasing.md`](../docs/releasing.md) |
| `AppScenario` | The end-to-end scenarios, which drive the app through macOS Accessibility |

It needs macOS 15 and the Command Line Tools. Xcode is optional: `@State` ships only with Xcode, so the views do without it. With the server running, from the repository root:

```sh
swift run --package-path mac LifeOS
```

The first build takes a few minutes, because it compiles gRPC and `protoc`. Add `--server ip:port` for a server on another address, and `--theme light` for the light theme. Without it, the app opens in the theme you used last.

```sh
swift test --package-path mac    # the rules
scripts/mac-e2e.sh               # the app against the real server, with screenshots in artifacts/e2e/mac
```

The scenarios run at the same time, each with its own database, server, and app. Name one to run it alone, as in `scripts/mac-e2e.sh changes`.

| Scenario | Checks |
| --- | --- |
| `dark`, `light` | Every screen, with the sample life of the design |
| `changes` | Saving on every screen, a change made in another window, and losing the server |
| `first-use` | Empty screens, and building a life from nothing |

They need Accessibility permission for your terminal, in System Settings > Privacy & Security, and an unlocked screen.

If Xcode is installed but its license is not accepted, `swift` and `git` refuse to run. Accept it with `sudo xcodebuild -license`, or use the Command Line Tools with `export DEVELOPER_DIR=/Library/Developer/CommandLineTools`.

Archivo is under the SIL Open Font License and Phosphor under the MIT license.
