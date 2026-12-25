---
name: user-test
description: Send subagents to use LifeOS as real people would, then file GitHub issues for the bugs and usability problems they run into, and shortlist the missing features for the user to pick from.
argument-hint: "[testers, 1-5, default 3 | persona names | all | everyday, ideas, or method] [focus] | recheck <issue>"
disable-model-invocation: true
---

# User test

Arguments: `$ARGUMENTS`. They start with who to send, and anything after that is the **focus**:

- **Names** of personas, such as `planner returner`: send those.
- **A group**: `everyday` sends `daily-user`, `planner`, and `weekly-reviewer`, for rough edges. `ideas` sends `switcher`, `knowledge-keeper`, and `delegator`, for what is missing. `method` sends `long-hauler`, `overcommitted`, and `returner`, for whether LifeOS helps over months.
- **`recheck <issue>`**: see [Recheck](#recheck).
- **`all`**: send everyone, in runs of 5, one run after another. Do steps 1 to 4 for each run, and close it before you open the next. Do step 5 once, for all of them.
- **A number**: send that many, those who have waited longest. A persona's last run is the newest `artifacts/user-test/<run>/` with a folder of its name. Those with none come first, and the lower number breaks a tie.
- **None of these**: the same, with 3.

A focus is something to get done. When it asks for features or ideas instead, testers go looking for gaps that no one fell into. Rewrite it as a task for each persona, such as "plan the week you come back from holiday", and tell the user what you made of it. When the focus is something that annoyed the user in their own app, give the testers the situation and not the complaint, and put what they find about it first in the report. It is the only evidence here from a real person.

Send 5 at once at most, because each runs an app, a server, and a database on this Mac. If more are asked for without `all`, send the first 5 and say so in the report.

You are the **moderator**. Testers know only what the window shows them; you know the code and the docs. They report what happened to them, and you decide what is an issue. The user has chosen to have bugs and usability problems filed without being asked first, in a public repository. Features wait for the user to pick them.

## 1. Open the sessions

Run `scripts/user-test.sh setup`. It prints the run's name. If it fails for Docker, a locked screen, or Accessibility permission, report `needs input:` with the fix it names, and stop.

The personas are the files in `personas/`, in the order of their numbers. A file's name without its number is the persona's name, and the session's. Open one for each tester, with the words that the file has after `open:`, if any: `scripts/user-test.sh open <run>/<name> <words>`.

The `cli-user` and the `delegator` get a terminal and no window. If `open` says that this checkout has no `lifeos` command, leave that tester out, and say so in the report.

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
- **Feature**: the tester tried to do something, the app has no way to, and going around it cost them something. Check in the source that there is none. When there is a way that they missed, it is a usability finding. A gap that cost nothing is dropped.

Testers who agree are not votes. They are one model, mostly on one sample life, so take it as a hint of where to look. The `delegator` plays both the person and the assistant, and understands itself too well: its failures say more than its successes.

Drop what comes from the **driver** and not the app:

- Testers cannot hover, so they see no tooltips, and links do not open. A row that is highlighted on its own is under the real pointer of this Mac.
- `fill` sets a field's whole text at once.
- `reopen`, `next-day`, and `skip` start in the theme that the session began with, whatever the tester switched to.
- Tab skips buttons unless Keyboard navigation is on in System Settings. `defaults read -g AppleKeyboardUIMode` fails or prints 0 when it is off.
- In a terminal session, the driver adds `--server` and `--today`, refuses those two and `--prod` and `--dev`, gives no input, and mixes errors into the output. Pipes and other programs are not possible. The `delegator`'s session takes `--prod` and leaves it out, so that `skills/lifeos` works as written.
- In the sample lives of a month, every Routine was created on the first day of the session. So “Nothing done yet”, and no warning about a neglected one, come from the sample and not the app.
- A name that `look` lists strangely is an accessibility finding only when a VoiceOver user would be misled by it.

Then compare each with the existing issues, by cause and not by title: `gh issue list --state all --limit 1000 --json number,title,state,stateReason,labels,body`. Open or closed, a match means the finding is already present, and it is dropped. The exception is a bug whose issue was closed as completed and that you have just reproduced: file it, with a link to the old one.

`docs/design-gaps.md` and "Decided against" in `docs/design.md` are not issues. Keep what they cover too, with a link to the section.

Drop a feature that [`docs/ideas.md`](../../../docs/ideas.md) has declined, unless this run shows something its reason did not weigh.

Done when every finding on the list is to be filed, for the shortlist, or dropped with a reason.

## 4. File the issues

File every bug and usability problem that is left, one issue for each. There is no limit on how many. Features go to step 5.

1. Publish the screenshots that the issues need, all at once: `scripts/user-test.sh publish <run> <name>/<number>...`. It prints an address for each.
2. Create the labels that are missing: `user-test` ("Found by a simulated user") and `usability` ("It works, but people get stuck or misled").
3. Create each issue with `gh issue create --body-file`, with the label `user-test` and one of `bug`, `usability`, or `enhancement`. Add `accessibility` where it applies. Create them one at a time, because GitHub slows down bursts. Check each with `gh issue view`: `gh issue list` can lag by minutes.

Titles say what a person runs into, in the words of `GLOSSARY.md`: "An Action added on a past day vanishes from the list", not "Fix Day list".

```markdown
**Who:** <persona, and what they were trying to do>

**What they did:** <the steps that led here>
**What they expected:** <...>
**What happened:** <...>

![<what the picture shows>](<address>)   <- for the CLI: the command and its output, in a code block

## Steps to reproduce        <- bugs only: the ones you ran, from the first screen
## What would help           <- usability and features: one modest suggestion. For a feature, the smallest version

<For a feature: the workaround and what it cost, and the case against it. Links to the design docs or an old issue, if any.>

Found by a simulated user in run `<run>`, on <commit><, with uncommitted changes>.
```

The commit is in `artifacts/user-test/<run>/version`.

Done when every bug and usability problem to be filed has an issue number.

## 5. Shortlist the features

Rank them by how often the need comes up in a life like the user's, what the workaround cost, and whether it comes back. LifeOS is for the user first, and for others maybe later. Keep the first 10 at most. Fewer is better: leave out what you would not build yourself.

For each, write:

- **The moment**: who, what they were trying to do, and the step or screenshot
- **The workaround**, and what it cost
- **The smallest version** that would have helped
- **The case against it**: what it adds to the app, what it goes against in the design, or who would never use it
- **Your advice**: file or decline, and what decides it. Advise to decline when the case against is the stronger one. The user has accepted every feature on the first two shortlists, so a list that only says “file” leaves the judging to nobody

Done when each has all five, and the ones below the cut have a line each.

## 6. Close and report

Run `scripts/user-test.sh close <run>`, also when an earlier step failed. Then report:

- each tester in a line or two: whether they got what they came for, and where it went wrong
- the issues filed, by kind, each with its link
- the shortlist, numbered, and the ones below the cut
- what was dropped, and why
- one `/user-test recheck <issue>` to run next: the closed `user-test` issue whose fix matters most to the user and has not been rechecked, if there is one

End by asking which numbers to file, and why the others are declined.

When the user answers, file the ones they picked, as in step 4 with the label `enhancement`. The run's log and screenshots are still in `artifacts/`. Add each one they declined to `docs/ideas.md`, with their reason in their words. If they gave none, write "no reason given". What they did not mention is undecided: leave it out of both.

## Recheck

`recheck <issue>` finds out whether a fix helped the person it was for. Read the issue with `gh issue view <issue>`. It names the persona and what they were trying to do, and its run is in its last line.

Check that the fix is in this checkout. If it is not, say so and stop. Then do steps 1 and 2 with that one persona, and with what they were trying to do as the focus. Say nothing of the issue or the fix, because a tester who knows what changed will find it.

Afterwards, find the same moment in the log, and report one of these, with its screenshots before and after: they got through, they got stuck in the same place, they got stuck somewhere new, or they never came to it. New findings go through steps 3 to 6. Leave the old issue as it is, and suggest reopening it if they got stuck in the same place.
