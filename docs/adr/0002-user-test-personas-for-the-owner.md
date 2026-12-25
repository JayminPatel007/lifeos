# The user-test personas are those the owner could be

Date: 2026-12-25
Status: Accepted

## Context

`/user-test` had 16 personas, which was too many to choose from. LifeOS has one user, its owner, who works from the keyboard and uses neither light mode nor larger text. It is expected to become open source in a few months.

The issues labelled `user-test` name the persona that ran into them. The practitioner is in 4, after two runs, and the switcher found 2 of those as well. The newcomer is in 11 and the low-vision user in 5, but as people who do not use LifeOS yet.

## Decision

Remove the practitioner, the newcomer, and the low-vision user. That leaves 13.

- The practitioner overlaps with the daily user, who also closes a day and starts the next, and with the switcher, who also brings deadlines and things that wait on others.
- The newcomer and the low-vision user come back before LifeOS becomes open source:

  ```sh
  git checkout 854156a -- .claude/skills/user-test/personas/1-newcomer.md \
    .claude/skills/user-test/personas/9-low-vision-user.md
  ```

  Then run `/user-test newcomer low-vision-user`.

The knowledge keeper takes the practitioner's place in the group `ideas`.

## Rejected options

- **Remove only the practitioner**: 15 is no easier to choose from than 16, and `/user-test` alone would still send the newcomer.
- **Remove none, and put every persona in a group**: the easiest to choose from, but it keeps the overlap and adds more to maintain. It is the next step if 13 is still too many.

## Consequences

- Until the two are back, no persona starts in light mode, and only the switcher starts with an empty app. Problems there can go unseen.
- `/user-test recheck` needs the persona's file. Issues #255 and #261 name the practitioner, so check those fixes by hand, or restore `14-practitioner.md` from `854156a` for it.
- Someone other than the owner using LifeOS sooner reopens this.
