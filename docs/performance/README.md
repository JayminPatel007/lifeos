# Performance of each release

Each release has a report here, such as `1.6.0.md`, and the same figures as JSON. It compares the release with the one before it. Both were measured in turns on one Mac, so a newer Mac or macOS does not look like a faster LifeOS. For the same reason, compare the two columns of one report, and not the figures of two reports.

## Before a release

```sh
scripts/perf.sh compare
```

This builds the current commit as a release is built, and measures it against the last release. It lists what got worse. It only tells you: whether to fix it first is your choice. `scripts/perf.sh compare 1.4.0` compares with an older release.

## After a release

```sh
scripts/perf.sh report 1.6.0
```

This measures the installed files of that release against the one before it, and writes the report. Commit both files.

## While it runs

- Leave the Mac alone, on power, and with other heavy programs closed.
- It needs Docker and the releases that `scripts/release.sh` keeps on this Mac.
- Every database is made for it and dropped. It opens the app in the background, on test data, and never touches the installed app or your data.

## What is measured

| Part | Measure |
| --- | --- |
| App | Starting it, opening each screen, a search, and its memory after all of that. The data is nine months of history and a day with 200 more Actions. A time ends when the fresh data is drawn |
| Server | One call, as its client sees it, by the `*_perf.rs` tests in `crates/server/tests` |
| Command line | `lifeos` from its start to its end, by `today_perf.rs` in `crates/cli/tests/cli` |

A figure is the middle one of three rounds, and each round is the median of its samples. `PERF_ROUNDS=5` takes more rounds. “New” means that the older release has no such figure. Releases up to 1.5.0 could not time the app.

## What counts as a change

Something is worse or better when it changed by more than 15%, and by at least 0.3 ms on the server, 2 ms on the command line, 5 ms in the app, or 10 MB of memory. Every round must agree on it too. When they do not, the report says that it is unclear, and `PERF_ROUNDS=5` can settle it. Smaller changes are noise. p95 is only there to read: on the same code it moves by up to 40%, so it decides nothing.

On 2026-12-25 a build was compared with itself. The app, the command line, and the memory stayed within 3%. On the server two of 15 figures moved by 15% and 20%, in rounds that disagreed, which is why the rounds have a say.

The rules are in [`crates/perf/src/comparison.rs`](../../crates/perf/src/comparison.rs).

## Finding the cause

A report says what is slow, and not why. Open the release build in Instruments with the Time Profiler, and with `--server` and `--today` so that it shows test data. For the server, run one probe by hand. Its first lines give the command, and it splits its time into the call, the query, and the rows.

## Why it works like this

Decided on 2026-12-25. These were passed over:

- **Fixed limits in `release.sh`.** Run twice on the same code, one probe failed its limit and then passed. Limits wide enough to never do that hide a slow drift.
- **[Criterion](https://github.com/criterion-rs/criterion.rs) and XCTest.** They give two reports to merge. Apple's performance tests [need an Xcode project](https://developer.apple.com/documentation/xcode/writing-and-running-performance-tests), which the app does not have.
- **[Bencher](https://bencher.dev).** It keeps the history outside this repository. It would suit a check on every pull request by several people, and can read the JSON after a small conversion.

Measuring both versions in turns on one machine [cancels out much of the noise](https://dev.to/quansightlabs/is-github-actions-suitable-for-running-benchmarks-111h).
