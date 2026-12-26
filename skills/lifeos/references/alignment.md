# Pillars, Guiding Principles, Life Aspirations, Goals, Projects, and Routines

Add `--prod --json` to each command. [SKILL.md](../SKILL.md) has the rules for all of them.

A Life Aspiration has Goals. A Goal has Projects and Routines. A Routine can also have no Goal, such as "Take the bins out". That is upkeep. A Project has Actions, and each time the user does a Routine is an Action too.

| Command | Does |
| --- | --- |
| `lifeos aspiration list` | Lists every Life Aspiration, without its `why` |
| `lifeos aspiration show <id>` | Shows one with its `why`, its Goals, and their Projects and Routines |
| `lifeos aspiration create '<title>'` | Adds one. `--why '<text>'` says why it matters |
| `lifeos aspiration status <id> <status>` | Sets `inactive`, or `active` again. An inactive one asks for nothing |
| `lifeos goal list` | Lists the Goals. `--aspiration <id>` and `--status <status>` choose some |
| `lifeos goal show <id>` | Shows a Goal with its Topics, Tracker, Projects, and Routines |
| `lifeos goal create '<title>' --aspiration <id> --target <date>` | Adds a Goal, which is not started yet. `--starts <date>` makes it active by itself on that day |
| `lifeos goal edit <id>` | Changes only what you give of `--title`, `--target`, `--starts`, and `--aspiration`. `--no-start` clears the start. Only a Goal that is not started can get another start |
| `lifeos goal status <id> <status>` | Sets `active`, `completed`, or `dropped`. `dropped` also drops its Projects that are not completed, and the open Actions of its Projects and Routines |
| `lifeos goal tracker <id> <tracker-id>` | Names the Tracker that measures it. `--no-tracker` in place of the id clears it. `--reach <number>` sets the number to reach, and without it the Goal has none |
| `lifeos project list` | Lists the Projects, also those that are not active. `--goal <id>` and `--status <status>` choose some |
| `lifeos project show <id>` | Shows a Project, its Goal, and in `actions` every Action it has had: open, done, and dropped, by Do Date |
| `lifeos project create '<title>' --goal <id> --target <date>` | Adds a Project, which is planned and not active yet |
| `lifeos project edit <id>` | Changes only what you give of `--title` and `--target` |
| `lifeos project status <id> <status>` | Sets `active`, `on-hold`, `completed`, or `dropped`. `dropped` also drops its open Actions |
| `lifeos routine list` | Lists every Routine |
| `lifeos routine show <id>` | Shows a Routine and its Goal, if it has one |
| `lifeos routine create '<title>' --goal <id> --days mon,wed,fri` | Adds a Routine that comes on those days. Leave `--goal` out for a chore or anything else that serves no Goal. `--month-day 1` in its place brings it every month on that day. Without either, it comes on none by itself. `--starts <date>` brings nothing before that day |
| `lifeos routine edit <id>` | Changes only what you give of `--title`, `--starts`, and `--days` or `--month-day`. Each of the two replaces the other. `--no-days` clears both, and `--no-start` clears the start |
| `lifeos routine pause <id>` | Stops it for now. `lifeos routine resume <id>` makes it active again |
| `lifeos routine drop <id>` | Drops it, with its open Actions. What was done stays done, and `resume` brings back the Routine alone |
| `lifeos pillars show` | Shows the user's Purpose and Pillars |
| `lifeos pillars edit --if-version <n>` | Changes only what you give of `--purpose '<text>'` and `--pillar '<text>'` |
| `lifeos principles show` | Shows the user's Guiding Principles, one page of what they live by |
| `lifeos principles edit --if-version <n> --text '<text>'` | Replaces the page |
| `lifeos principles edit --append --text '<text>'` | Adds a paragraph to it |

- A target is the day to reach a Goal or finish a Project by.
- `--pillar` can be repeated, up to 6 times. Together they replace every Pillar, so give also those that stay. `--no-pillars` removes them all.
- For a text of several lines, use `--why-file <path>`, `--purpose-file <path>`, or `--text-file <path>` for the Guiding Principles, where `-` is stdin. `--append` adds a paragraph to the Purpose or to that page.

| | Starts as | Can become |
| --- | --- | --- |
| Life Aspiration | `active` | `inactive`, and back |
| Goal | `not-started` | From `not-started`: `active` or `dropped`. From `active`: `completed` or `dropped`. From those two: `active` |
| Project | `planned` | From `planned`: `active`, `on-hold`, or `dropped`. From `active`: `on-hold`, `completed`, or `dropped`. From `on-hold`: `active` or `dropped`. From `completed` or `dropped`: `active` |
| Routine | `active` | From `active`: `paused` or `dropped`. From `paused`: `active` or `dropped`. From `dropped`: `active` |

## Plan a Goal

Take each id from the answer before. Ask for a target if the user gave none.

1. `lifeos aspiration list` finds the Life Aspiration that the Goal serves. If none fits, ask before you add one.
2. `lifeos goal create 'Run a 10K' --aspiration <id> --target 2027-06-30`
3. `lifeos project create 'Build a base' --goal <goal-id> --target 2027-03-31`
4. `lifeos action add 'Buy running shoes' --project <project-id>` adds the first Action.
5. When the user starts now, run `lifeos goal status <goal-id> active` and `lifeos project status <project-id> active`. If they start on a later day, give the Goal `--starts <date>`, and it becomes active then. If they did not say when they start, ask. `lifeos projects` lists only Active Projects.

## Answers

`goal show` prints this:

```json
{
  "schema_version": 1,
  "goal": {
    "id": "0198b1c2-2222-7a10-9c44-5a1f0e6b2d71",
    "title": "Run a 10K",
    "status": "active",
    "target": "2027-06-30",
    "starts_on": null,
    "created_on": "2027-01-04",
    "aspiration": { "id": "0198b1c2-3333-7a10-9c44-5a1f0e6b2d71", "title": "Health that lasts" },
    "topics": [],
    "tracker": { "id": "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71", "title": "Longest run" },
    "number_to_reach": "10",
    "latest_value": { "date": "2027-01-27", "value": "6.5" },
    "projects": [
      { "id": "0198b1c2-1111-7a10-9c44-5a1f0e6b2d71", "title": "Build a base", "status": "active", "target": "2027-03-31" }
    ],
    "routines": [
      { "id": "0198b1c2-4444-7a10-9c44-5a1f0e6b2d71", "title": "Morning run", "status": "active", "days": ["mon", "fri"], "month_day": null, "starts_on": null, "created_on": "2027-01-04" }
    ]
  }
}
```

- To say how close a Goal is, read `latest_value` out of `number_to_reach`, here 6.5 of 10. The value can be old, so say its `date`. Only a `number` Tracker can have a number to reach. Each of the three is `null` when the Goal has none.
- `goal list` prints `goals`, by Life Aspiration and then by target, with `topic_ids`, `tracker_id`, and `number_to_reach`. `project list` prints `projects`, and `routine list` prints `routines`, each with its `goal`. A Routine without a Goal has `null` there.
- `aspiration show` has `needs_active_goal`, which is true when an active Life Aspiration has no active Goal. Each active Project in it has `open_actions`. With 0, the Project has no next Action.
- A `create` or a change prints the `aspiration`, `goal`, `project`, or `routine`, with the ids of what it links to and no titles.
- `pillars show` and `pillars edit` print `pillars_and_purpose`, with `purpose`, `pillars`, and `version`.
- `principles show` and `principles edit` print `guiding_principles`, with `text` and `version`. The page has a version of its own. The text is Markdown, with tables, task lists, footnotes, and the rest of the extended syntax, and the app shows it formatted.

## Rules

- Ask before you drop a Goal, a Project, or a Routine. First say what goes with it. For a Goal, that is its Projects that are not completed, from `lifeos goal show <id>`, and its open Actions. For a Project or a Routine, that is its open Actions. `lifeos action list` lists open Actions, each with its Project or Routine.
- After you drop a Goal, a Project, or a Routine, `dropped` has the `action_ids` that went with it, and in `star_lost_ids` those of them that lost a star. For a Goal, it also has the `projects`, each with its `status_before`. Keep them. `lifeos undo` brings all of it back as it was, with stars, `not-started`, and `planned`, while the drop is the last change that `lifeos` made. [SKILL.md](../SKILL.md#undo) says when it can. `active`, and `routine resume` for a Routine, brings back that one thing alone. After other changes, run `lifeos project status <id> active` for each of the `projects`, and for one that was on hold also `on-hold`. Last, run `lifeos action reopen <id>` for each Action. Stars, `not-started`, and `planned` do not come back this way. **Undo** in the app takes back only a drop made in the app.
- LifeOS cannot delete a Goal, and nothing else on this page either. Say so. For a Goal, offer to drop it, which deletes nothing. For a Project, offer to drop it, or to put it on hold if the user may come back to it. For a Routine, offer to drop it, or to pause it if the user may come back to it.
- `lifeos` cannot change the title or the `why` of a Life Aspiration. Say so.
- When the user lets go of a Life Aspiration for now, or does not want to be asked for a Goal in it, offer to make it `inactive`. Its Goals, Projects, and Routines keep their status, and its open Actions stay on their days. Its Routines bring nothing new, and no review counts what is missing in it. `active` brings all of that back.
- The Guiding Principles are private. Read them only when the user asks about them, and rewrite them as the Purpose, with `principles show` first.
- To rewrite the Purpose or the Pillars, read them with `pillars show`, show the user the new text, and save it with `--if-version` and that `version`.
- A Routine brings Actions only while it, its Goal, and its Life Aspiration are all active, and none before the `starts_on` of either. One without a Goal waits only for itself. The Goal of a Routine cannot change. Say so, and offer to make a new Routine and drop the old one.
- A Goal with a `starts_on` becomes active the first time the app is opened, or `lifeos today` runs, on that day or later. Until then `goal list` says `not-started`. Setting `active` by hand starts it now and clears the day.
- A Routine comes on days of the week or on one day of the month, not both. A month without that day has it on its last day, so `--month-day 31` is the last day of every month. For "every 1st and 15th", make two Routines. It cannot come every two weeks or once a year. Say so.
- A Routine with days of the week comes only on a day when the app is opened or `lifeos today` runs. One with a day of the month that was missed comes the next time, in the Backlog with its own date. A new Routine does not bring a day that has passed already, so offer to add this month's Action.
- To find the Actions of a Project, use `lifeos action list` and keep those with its `project`.
