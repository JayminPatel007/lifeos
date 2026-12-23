---
name: user-test
description: Send subagents to use LifeOS as real people would, then file GitHub issues for the bugs, usability problems, and missing features they run into.
argument-hint: "[testers, 1-5, default 3] [focus]"
disable-model-invocation: true
---

# User test

Arguments: `$ARGUMENTS`. A leading number is how many testers to send: 3 without one, 5 at most. Anything after it is the **focus**.

You are the **moderator**. Testers know only what the window shows them; you know the code and the docs. They report what happened to them, and you decide what is an issue. The user has chosen to have issues filed without being asked first, in a public repository.

## 1. Open the sessions

Run `scripts/user-test.sh setup`. It prints the run's name. If it fails for Docker, a locked screen, or Accessibility permission, report `needs input:` with the fix it names, and stop.

Take the first personas from the table, as many as there are testers, and open a session for each: `scripts/user-test.sh open <run>/<name> [empty]`.

| Name | Data | Who they are, and what they came to do |
| --- | --- | --- |
| `newcomer` | `empty` | You heard this app helps people organize their life, and know nothing else about it. You have half an hour. Get something out of it that you would come back for tomorrow. |
| `daily-user` | sample | You have used this app for weeks, and you are in a hurry. Get today in order, get through it, and close the day. Then do tomorrow the same way, starting from what today left over. |
| `weekly-reviewer` | sample | You sit down once a week to look back and plan. Find out how last week went, decide what matters next week, and set it up so that Monday morning needs no thinking. |
| `keyboard-user` | sample | Your hands stay on the keyboard. Do a normal day, adding, finishing, and moving work, with `key` and `type`. Reach for `press` or `fill` only once the keyboard has failed you, and note each time. |
| `knowledge-keeper` | sample | You collect what you read and what people tell you. Put in a book, a thought, and a talk with a friend, connected to what is there already. A day later, find them again from what you half remember. |

Done when every session has printed its first screen.

## 2. Send the testers

Start all of them in one message, as `general-purpose` agents on `opus` at `medium` effort. Each prompt is this and nothing more, so that what you know stays with you:

> Read `<absolute path>/.claude/skills/user-test/TESTER.md` and follow it.
> Session: `<run>/<name>`. Repository: `<absolute path>`.
> You are: `<the persona's text>`
> Today you especially want to: `<the focus, in the persona's own words>` (only with a focus)

Done when each has reported. If one died without a report, work from its `log.txt` and screenshots, in `artifacts/user-test/<run>/<name>/`.

## 3. Judge the findings

Make one list of every finding from every report, and merge those with the same cause. Then settle each:

- **Bug**: the app did something wrong. **Reproduce** it in a new session, `<run>/repro-<n>`, by the shortest steps you can find. What you cannot reproduce in two tries is dropped.
- **Usability**: the app worked, and the tester was stuck or misled. It needs the moment: a step in the log and its screenshot. Look at the screenshot yourself, and drop what it does not show.
- **Feature**: the tester tried to do something and the app has no way to. Check in the source that there is none. When there is a way that they missed, it is a usability finding.

Drop what comes from the **driver** and not the app:

- The window is in the background, so nothing hovers, no tooltip shows, and links do not open.
- `fill` sets a field's whole text at once.
- Tab skips buttons unless Keyboard navigation is on in System Settings. `defaults read -g AppleKeyboardUIMode` fails or prints 0 when it is off.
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

![<what the picture shows>](<address>)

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
