---
name: user-test
description: Send subagents to use LifeOS as real people would, then file GitHub issues for the bugs, usability problems, and missing features they run into.
argument-hint: "[testers, 1-5, default 3 | persona names] [focus]"
disable-model-invocation: true
---

# User test

Arguments: `$ARGUMENTS`. They start with who to send, and anything after that is the **focus**:

- **Names** of personas, such as `planner returner`: send those.
- **A number**: send that many, from the first persona on.
- **Neither**: send the first 3.

Send 5 at most, because each runs an app, a server, and a database on this Mac. If more are asked for, send the first 5 and say so in the report.

You are the **moderator**. Testers know only what the window shows them; you know the code and the docs. They report what happened to them, and you decide what is an issue. The user has chosen to have issues filed without being asked first, in a public repository.

## 1. Open the sessions

Run `scripts/user-test.sh setup`. It prints the run's name. If it fails for Docker, a locked screen, or Accessibility permission, report `needs input:` with the fix it names, and stop.

The personas are the files in `personas/`, in the order of their numbers. A file's name without its number is the persona's name, and the session's. Open one for each tester, with the words that the file has after `open:`, if any: `scripts/user-test.sh open <run>/<name> <words>`.

The `cli-user` gets a terminal and no window. If `open` says that this checkout has no `lifeos` command, leave that tester out, and say so in the report.

Done when every session you kept has printed its first screen or, for a terminal, that `lifeos` is installed.

## 2. Send the testers

Start all of them in one message, as `general-purpose` agents on `opus` at `medium` effort. Each prompt is this and nothing more, so that what you know stays with you:

> Read `<absolute path>/.claude/skills/user-test/TESTER.md` and follow it.
> Session: `<run>/<name>`. Repository: `<absolute path>`.
> You are the person in `<absolute path>/.claude/skills/user-test/personas/<file>`. Read it.
> Today you especially want to: `<the focus, as this persona would put it, without the app's own terms>` (only with a focus)

Done when each has reported. If one died without a report, work from its `log.txt` and screenshots, in `artifacts/user-test/<run>/<name>/`.

## 3. Judge the findings

Make one list of every finding from every report, and merge those with the same cause. Then settle each:

- **Bug**: the app did something wrong. **Reproduce** it in a new session, `<run>/repro-<n>`, by the shortest steps you can find. What you cannot reproduce in two tries is dropped.
- **Usability**: the app worked, and the tester was stuck or misled. It needs the moment: a step in the log and its screenshot. Look at the screenshot yourself, and drop what it does not show. The UI/UX auditor need not have been stuck: a flaw that the screenshot shows is enough, when they say whom it would trip up and how. Drop matters of taste. A terminal session has no screenshots: there, the moment is the command and what it printed, in `log.txt`.
- **Feature**: the tester tried to do something and the app has no way to. Check in the source that there is none. When there is a way that they missed, it is a usability finding.

Drop what comes from the **driver** and not the app:

- Testers cannot hover, so they see no tooltips, and links do not open. A row that is highlighted on its own is under the real pointer of this Mac.
- `fill` sets a field's whole text at once.
- `reopen` and `next-day` start in the theme that the session began with, whatever the tester switched to.
- Tab skips buttons unless Keyboard navigation is on in System Settings. `defaults read -g AppleKeyboardUIMode` fails or prints 0 when it is off.
- In a terminal session, the driver adds `--server` and `--today`, refuses those two and `--prod` and `--dev`, gives no input, and mixes errors into the output. Pipes and other programs are not possible.
- A name that `look` lists strangely is an accessibility finding only when a VoiceOver user would be misled by it.

Then compare each with the existing issues, by cause and not by title: `gh issue list --state all --limit 1000 --json number,title,state,stateReason,labels,body`. Open or closed, a match means the finding is already present, and it is dropped. The exception is a bug whose issue was closed as completed and that you have just reproduced: file it, with a link to the old one.

`docs/design-gaps.md` and "Decided against" in `docs/design.md` are not issues. File what they cover too, with a link to the section.

Done when every finding on the list is either to be filed or dropped with a reason.

## 4. File the issues

File everything that is left, one issue for each. There is no limit on how many.

1. Publish the screenshots that the issues need, all at once: `scripts/user-test.sh publish <run> <name>/<number>...`. It prints an address for each.
2. Create the labels that are missing: `user-test` ("Found by a simulated user") and `usability` ("It works, but people get stuck or misled").
3. Create each issue with `gh issue create --body-file`, with the label `user-test` and one of `bug`, `usability`, or `enhancement`. Add `accessibility` where it applies.

Titles say what a person runs into, in the words of `GLOSSARY.md`: "An Action added on a past day vanishes from the list", not "Fix Day list".

```markdown
**Who:** <persona, and what they were trying to do>

**What they did:** <the steps that led here>
**What they expected:** <...>
**What happened:** <...>

![<what the picture shows>](<address>)   <- for the CLI: the command and its output, in a code block

## Steps to reproduce        <- bugs only: the ones you ran, from the first screen
## What would help           <- usability and features: one modest suggestion

<How many testers ran into it, if more than one. Links to the design docs or an old issue, if any.>

Found by a simulated user in run `<run>`, on <commit><, with uncommitted changes>.
```

The commit is in `artifacts/user-test/<run>/version`.

Done when every finding to be filed has an issue number.

## 5. Close and report

Run `scripts/user-test.sh close <run>`, also when an earlier step failed. Then report:

- each tester in a line or two: whether they got what they came for, and where it went wrong
- the issues filed, by kind, each with its link
- what was dropped, and why
