# LifeOS for Mac

The Swift client, which will replace `crates/client`. It has the Day screen of [`docs/design.md`](../docs/design.md) so far.

| Target | Holds |
| --- | --- |
| `LifeOSDomain` | The rules, with no UI and no network |
| `LifeOSServer` | The gRPC client. `lifeos` links to `proto/lifeos`, and the build generates the messages from it |
| `LifeOSUI` | The screens, colors and fonts |
| `LifeOS` | The app |
| `DayScenario` | The end-to-end scenario, which drives the app through macOS Accessibility |

It needs macOS 15 and the Command Line Tools. Xcode is optional: `@State` ships only with Xcode, so the views do without it. With the server running, from the repository root:

```sh
swift run --package-path mac LifeOS
```

The first build takes a few minutes, because it compiles gRPC and `protoc`. Add `--server ip:port` for a server on another address, and `--theme light` for the light theme.

```sh
swift test --package-path mac    # the rules
scripts/mac-e2e.sh               # the app against the real server, with screenshots in artifacts/e2e/mac-day
```

The scenario needs Accessibility permission for your terminal, in System Settings > Privacy & Security.

Archivo is under the SIL Open Font License and Phosphor under the MIT license.
