# Actions

Add `--prod --json` to each command. [SKILL.md](../SKILL.md) has the rules for all of them.

| Command | Does |
| --- | --- |
| `lifeos action list` | Lists every open Action, whatever its Do Date, and those done, dropped, or due today. `--from <date>` and `--to <date>` choose other days, `--days-only` leaves out the open Actions due on any other day, and `--project <id>` lists those of one Project |
| `lifeos action add '<title>'` | Adds an Action. Options are below |
| `lifeos action complete <id>` | Marks it done. `--on <date>` if it was done on an earlier day |
| `lifeos action reopen <id>` | Opens a done or dropped Action again |
| `lifeos action move <id> --to <date>` | Moves an open Action to another Do Date |
| `lifeos action drop <id>` | Drops an open Action. Nothing is deleted |
| `lifeos action rename <id> '<title>'` | Changes its title |
| `lifeos action priority <id> <priority>` | Changes its priority |
| `lifeos action time <id> <time>` | Sets its time of day, such as `15:30`, `3pm`, or `'3:30 pm'`. `--no-time` in place of the time clears it |
| `lifeos action link <id> --project <id>` | Links it to a Project. `--no-project` unlinks it. Either takes it away from its Routine |
| `lifeos action neurobit <id> <neurobit-id>` | Sets the NeuroBit it puts to use. `--no-neurobit` in place of the id clears it |
| `lifeos routine add-today <routine-id>` | Puts an Active Routine on today's list. `--priority <p>` sets the priority. A repeat adds nothing |

`action add` takes `--do <date>`, `--priority <p>` (default `p2`), `--time <time>`, `--project <id>`, `--neurobit <id>`, and `--topic <id>`, which can be repeated.

A priority is `urgent`, `scheduled`, `p1`, `p2`, `p3`, `p4`, `quick`, or `reminder`.

## Answers

`today` prints this. `completed_today` has the same items, with a `null` `timing` and no `starred`.

```json
{
  "schema_version": 1,
  "date": "2027-01-11",
  "open": [
    {
      "id": "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71",
      "title": "Fix the sign-up email",
      "state": "open",
      "do_date": "2027-01-11",
      "time": "15:30",
      "priority": "p1",
      "completed_on": null,
      "dropped_on": null,
      "timing": "today",
      "starred": true,
      "project": { "id": "0198b1c2-1111-7a10-9c44-5a1f0e6b2d71", "title": "Open Fieldnote to customers" },
      "routine": null,
      "neurobit_id": null,
      "topic_ids": []
    }
  ],
  "completed_today": []
}
```

- `action list` prints `from`, `to`, and `actions` by Do Date. Each has `project`, `routine`, `neurobit`, and `topics` with their titles, and no `timing`. To answer about some days, such as next week, use `--days-only`. One done or dropped on those days is listed too, whatever its `do_date`.
- Every change prints the changed `action`, with `project_id`, `routine_id`, `neurobit_id`, and `topic_ids`.
- `projects` prints `projects`, each with `id` and `title`.

## Rules

- `action add` with `--time` or `--topic` can add the Action and then fail. The error then says that the Action was added. Correct the command and run it again with `--id <action_id>`.
- For an Action that is not on `today`, find its id with `action list`.
- An open Action of a day that has passed is in the Backlog. Move it to today when the user wants to do it now.
