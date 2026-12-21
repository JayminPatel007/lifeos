# Moving the client to Swift, in the new design

The egui client becomes a native Mac app in `mac/`, drawn as [`design.md`](design.md) describes. The Rust server, the gRPC contract, and the database stay. This plan replaces section 14 of the design, "Building it in egui".

## Decisions

| Decision | Reason |
| --- | --- |
| Swift and SwiftUI, macOS 15 or later | The owner chose it on 2026-12-21 to get closest to the design |
| Where `design.md` and a screenshot disagree, `design.md` wins | The document says so |
| Dark is the default theme | The owner approved the app opening in it on 2026-12-21 |
| The rules in `LifeOSDomain`, gRPC in `LifeOSServer`, screens in `LifeOSUI` | The rules can be tested in milliseconds, with no window and no server |
| Three new server reads, not the ten in section 11 | See below |
| The egui client stays until the last step | There is a working app the whole time |

## New server reads

| Read | Gives |
| --- | --- |
| `FocusService.ListActions(from, to)` | Every open Action, and every Action completed in the range. Coming days, past days, squares, circles, next Actions, and things to fix all follow from it |
| `AlignmentService.ListAlignment()` | Every Life Aspiration, Goal, Project, and Routine. Goals carry their Topics, so this also gives the Goals of each Topic |
| `KnowledgeService.ListInteractions(from)` | Every interaction since a day, for the People chart |

None needs a migration.

## Steps

Each step is a commit that leaves the app working. A step is done when its rules have unit tests, a scenario drives its screens in the real app against the real server, and its screenshots have been compared with `docs/design/`.

- [x] **1. Day, first version.** Colors, type, icons, time strip, navigation, Actions, Goal cards, curves, Trackers.
- [x] **2. Server reads.** The three above, with server tests. Day moves to them.
- [x] **3. Shared parts and the rest of Day.** Dialog, menu, fields, Topic picker, Action menu, End of day panel, Mark notable, keyboard shortcuts, remembered theme.
- [x] **4. Week** and the weekly review drawer.
- [x] **5. DuoCycle**, its form, and the screen without one.
- [x] **6. Alignment Zone.** Overview, Purpose and Pillars, a Life Aspiration, and the Goal, Project, and Routine forms.
- [x] **7. Year**, annual review, and Trackers.
- [x] **8. Knowledge.** Topics, a Topic, NeuroBits, People, Remembrance.
- [x] **9. Speed.** With 20 Goals, 100 Projects, and 200 Actions, Week and a Life Aspiration open in 0.3 s in an optimized build. Day takes 0.5 to 0.6 s when it lists every one of the Actions due by then, nearly all of it in SwiftUI.
- [ ] **10. Remove the egui client**, `crates/client` and `crates/e2e`, and update the README. This waits for the owner's word, because it deletes the working client and its tests.

## Risks

- **Two clients on one contract.** Until step 10, a change to a `.proto` file must build in Rust and Swift. New calls are added and none is changed.
- **The build uses only the Command Line Tools.** They have no `@State` and no UI tests. View state lives in observable objects, and the scenarios drive the app through macOS Accessibility. Shipping a signed app will need Xcode.
- **The scenarios need Accessibility permission** for the terminal, so they do not run on a build server as they are.
