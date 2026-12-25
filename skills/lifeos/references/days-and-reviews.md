# Days and reviews

Add `--prod --json` to each command. [SKILL.md](../SKILL.md) has the rules for all of them.

## Days

| Command | Does |
| --- | --- |
| `lifeos day show` | Shows today's Success Actions and reflection. A date after it shows that day |
| `lifeos day star <action-id>` | Makes an Action of today a Success Action. A day has up to 3 |
| `lifeos day unstar <action-id>` | Takes the star away |
| `lifeos day reflect --append --reflection '<text>'` | Adds a paragraph to today's reflection |
| `lifeos day reflect --if-version <n> --reflection '<text>'` | Replaces today's reflection |

`star`, `unstar`, and `reflect` take `--on <date>` for another day. For a text of several lines, use `--reflection-file <path>`, or `--reflection-file -` for stdin.

Every `day` command prints the day as it is now:

```json
{
  "schema_version": 1,
  "day": {
    "date": "2027-01-11",
    "success": [{ "id": "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71", "title": "Fix the sign-up email" }],
    "reflection": "Slept well.",
    "version": 3
  }
}
```

- When the day has 3 stars already, `day star` fails with `invalid`, and `success` in the error has the three. Ask which one to `unstar`.
- A star needs an Action that is on that day. For one on another day, move the Action first, or star it with `--on`.
- When the user tells you about their day, use `--append`. Write what they said, in their words.
- To rewrite a reflection, read it with `day show`, and show the user the new text before you save it with `--if-version` and that `version`.
- When a `reflect --append` exits 3, it may have landed. Read the day before you run it again, or the paragraph is there twice.

## DuoCycles

A DuoCycle is eight weeks from a Monday, with 1 to 3 priorities: what would make it a success.

| Command | Does |
| --- | --- |
| `lifeos duo-cycle list` | Lists every DuoCycle by start: the past ones, this one, and what is planned |
| `lifeos duo-cycle show` | Shows the DuoCycle that holds today |
| `lifeos duo-cycle create --start <monday> --priority '<title>'` | Plans one, for this week or for any later one that is free. Repeat `--priority` for up to 3 |
| `lifeos duo-cycle move --on <date> --to <monday>` | Moves the one that holds `<date>`, with its priorities. Only until it begins |
| `lifeos duo-cycle remove --on <date>` | Removes the one that holds `<date>`, with its priorities. Only until it begins |
| `lifeos duo-cycle priority add '<title>'` | Adds a priority. `--goal <id>` links it to a Goal |
| `lifeos duo-cycle priority edit <n>` | Changes only what you name: `--title '<title>'`, and `--goal <id>` or `--no-goal` |
| `lifeos duo-cycle priority remove <n>` | Removes a priority. The ones after it move up by one |
| `lifeos duo-cycle priority achieve <n>` | Marks a priority achieved |
| `lifeos duo-cycle priority unachieve <n>` | Marks it not achieved |

`show` and every `priority` command take `--on <date>` for the DuoCycle that holds that day. `edit`, `move`, and both `remove` commands take `--if-version <n>`. Every command but `list` and `duo-cycle remove` prints the DuoCycle as it is now. `list` prints them under `duo_cycles`, and `duo-cycle remove` prints what it was under `removed`:

```json
{
  "schema_version": 1,
  "duo_cycle": {
    "id": "0198b1c2-2222-7a10-9c44-5a1f0e6b2d71",
    "start": "2027-01-11",
    "end": "2027-03-07",
    "week": 1,
    "priorities": [
      {
        "number": 1,
        "title": "Run three times a week",
        "goal": { "id": "0198b1c2-3333-7a10-9c44-5a1f0e6b2d71", "title": "Run a 10K" },
        "achieved": false
      }
    ],
    "version": 2
  }
}
```

- `<n>` is the `number` of the priority. Read the DuoCycle first, and send its `version` with `edit` and `remove`, so that the number still means the same priority.
- After the first week, the titles and Goals are locked. Then only `achieve` and `unachieve` work.
- Ask before you remove a DuoCycle or a priority, or replace a title. `lifeos undo` takes back the removal of a DuoCycle, with its Goals, while that is the last change ([SKILL.md](../SKILL.md#undo)). After other changes, run `create` with its `start` and priorities, then `priority edit <n> --goal <id>` for each Goal.
- When a `priority add` exits 3, it may have landed. Show the DuoCycle before you run it again, or the priority is there twice.

### The review of a DuoCycle

Once a DuoCycle is over, it can have a review, one text about its eight weeks.

| Command | Does |
| --- | --- |
| `lifeos duo-cycle review show` | Shows the review of the last DuoCycle that is over |
| `lifeos duo-cycle review edit --append --notes '<text>'` | Adds a paragraph to it |
| `lifeos duo-cycle review edit --if-version <n> --notes '<text>'` | Replaces the text |
| `lifeos duo-cycle review complete --if-version <n>` | Completes the review. It is read-only then |
| `lifeos duo-cycle review reopen` | Opens a complete review again |

Each takes `--on <date>` for the DuoCycle that holds that day. One that is not over yet is `not_found`. `--notes-file <path>` works as for a week. Every one of them prints `duo_cycle_review`, with `duo_cycle_id`, `start`, `end`, `notes`, `completed`, and `version`. `lifeos duo-cycle show --on <start>` has its priorities, and `annual-review show` has every review of the year.
- `week` is the week of the day you asked about, and `null` after `create` and in `list`.
- `not_found` can mean that no DuoCycle holds the day. Offer to start one.

## Weekly reviews

| Command | Does |
| --- | --- |
| `lifeos weekly-review show` | Shows this week's review, and what happened on its days |
| `lifeos weekly-review check <step>` | Checks off a step |
| `lifeos weekly-review uncheck <step>` | Takes the check away |
| `lifeos weekly-review edit --append --notes '<text>'` | Adds a paragraph to the notes |
| `lifeos weekly-review edit --if-version <n> --notes '<text>'` | Replaces the notes |
| `lifeos weekly-review complete --if-version <n>` | Completes the review. It is read-only then |
| `lifeos weekly-review reopen` | Opens a complete review again |

Each takes `--week <date>`, with any day of the week. For notes of several lines, use `--notes-file <path>`, or `--notes-file -` for stdin.

A step is `pillars`, `aspirations-without-goal`, `stalled-projects`, `duo-cycle-priorities`, or `plan-next-week`.

`show` prints this. A change prints only `weekly_review`. The example has one step and one day of each list:

```json
{
  "schema_version": 1,
  "weekly_review": {
    "week": "2027-01-11",
    "steps": [{ "step": "pillars", "done": true }],
    "notes": "Rest more.",
    "completed": false,
    "version": 4
  },
  "rollup": {
    "days": [
      {
        "date": "2027-01-11",
        "actions_completed": 3,
        "success": [{ "id": "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71", "title": "Fix the sign-up email", "done": true }],
        "reflection": "Slept well.",
        "values": [{ "tracker": { "id": "0198b1c2-4444-7a10-9c44-5a1f0e6b2d71", "title": "Sleep" }, "value": "7.5" }]
      }
    ],
    "asks_for_fixes": true,
    "aspirations_without_goal": 1,
    "unserved_aspirations": [{ "id": "0198b1c2-3333-7a10-9c44-5a1f0e6b2d71", "title": "Learn Spanish" }],
    "stalled_projects": 0,
    "projects_without_action": [],
    "duo_cycle": { "id": "0198b1c2-2222-7a10-9c44-5a1f0e6b2d71", "week": 1 },
    "trackers": [
      {
        "tracker": { "id": "0198b1c2-4444-7a10-9c44-5a1f0e6b2d71", "title": "Sleep" },
        "days_recorded": 1,
        "average": "7.5",
        "yes_days": null
      }
    ]
  }
}
```

- `unserved_aspirations` are the Life Aspirations with no active Goal, and `aspirations_without_goal` counts them. `projects_without_action` are the Active Projects with no open Action, and `stalled_projects` counts them. All are as of now, also for a past week. With `asks_for_fixes` false they are not about that week, so leave them out. That is so once the week is over and its review complete, or one week later.
- `average` and `value` are exact text. Do not round them. A Yes/No Tracker has `yes_days` in place of an `average`.

### Do a weekly review with the user

1. Agree on the week. On a Monday, the user often means the week before: `--week <a day of it>`. Use the same `--week` in every command below.
2. Run `weekly-review show`. Say what was done, which Success Actions were not, and what the Trackers say.
3. Go through each step that is not done, in order. Check it off with `weekly-review check <step>` once the user says that it is done.
   - `pillars`: run `lifeos pillars show`, and ask how the week fits them. This is their thinking, not yours.
   - `aspirations-without-goal`: name each of the `unserved_aspirations`, and ask what to aim for.
   - `stalled-projects`: ask for a next Action for each of the `projects_without_action`, and add it with `lifeos action add '<title>' --project <id>`.
   - `duo-cycle-priorities`: run `lifeos duo-cycle show`, and ask how each priority goes. Mark one achieved only when the user says so.
   - `plan-next-week`: run `lifeos action list --from <next Monday> --to <next Sunday> --days-only`, and add or move Actions as the user decides.
4. Ask what to note, and save it with `weekly-review edit --append`.
5. Show the notes and the steps, and ask whether to complete the review. If they say yes, run `weekly-review complete --if-version <version>` with the `version` of what you showed. Steps can stay open.

## Annual reviews

| Command | Does |
| --- | --- |
| `lifeos annual-review show` | Shows this year's review, and what happened in the year |
| `lifeos annual-review edit --append --highlights '<text>'` | Adds a paragraph to the highlights |
| `lifeos annual-review edit --if-version <n> --lessons '<text>'` | Replaces the lessons |
| `lifeos annual-review complete --if-version <n>` | Completes the review. It is read-only then |
| `lifeos annual-review reopen` | Opens a complete review again |

Each takes a year right after its name, as in `annual-review show 2026`. `edit` takes one or more of `--highlights`, `--lessons`, and `--next-focus`, which is the focus of the year after. Each has a form for a file, such as `--lessons-file <path>`, and one of them can be `-` for stdin. With `--append`, every text you give is added to its own field. Without it, every text you give replaces its field.

`annual_review` has `year`, `highlights`, `lessons`, `next_focus`, `completed`, and `version`. A change prints only that. `show` also prints `rollup`:

- `actions_completed`, and `weekly_reviews_completed` out of the year's `weeks`. In the year that LifeOS was first used, `weeks` counts from the first week with anything in it, and `weeks_since` is its Monday. It is `null` in a later year
- `goals_completed`, each with `id`, `title`, and `target`. A Goal is in the year of its target date
- `goals_dropped`, the same with `dropped_on`, the day that puts it in this year. It is `null` for one from before LifeOS kept that day, which is in the year of its target. Name them only when the user asks what they let go of
- `duo_cycles` that start in the year, each with its `priorities`, how many are `achieved`, and its `review`, with `notes` and `completed`, or `null` for one that was never reviewed
- `notables`, a `count` for each `kind`
- `trackers`, as in a weekly review, each with the averages of its 12 `months`. A month with no value is `null`. For a Yes/No Tracker, a month is the share of yes days, such as `0.67`. `month_days` says how many days with a value each month is from. Do not call a month the best on a few days

## Rules for reviews

- Reviews are private, also those of a DuoCycle, and `weekly-review show` also has the week's reflections. Read one only when the request needs it, and do not copy it into other tools or files.
- Ask before you complete or reopen a review.
- A complete review is read-only. An edit of one fails with `refused`. Tell the user, and reopen it only if they say so. Complete it again after the edit.
- When the user tells you what to note, use `--append`. To rewrite a text, read it with `show`, show the user the new text, and save it with `--if-version` and that `version`.
- When an `edit --append` exits 3, it may have landed. Read the review before you run it again.
