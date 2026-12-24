# Actions

Add `--prod --json` to each command. [SKILL.md](../SKILL.md) has the rules for all of them.

| Command | Does |
| --- | --- |
| `lifeos action list` | Lists every open Action, whatever its Do Date, and those done, dropped, or due today. `--from <date>` and `--to <date>` choose other days, `--days-only` leaves out the open Actions due on any other day, and `--project <id>` lists those of one Project |
| `lifeos action show <id>` | Shows one Action, whatever its day and state, with its note and its links |
| `lifeos action add '<title>'` | Adds an Action. Options are below |
| `lifeos action complete <id>...` | Marks one or several done. `--on <date>` if that was on an earlier day |
| `lifeos action reopen <id>` | Opens a done or dropped Action again |
| `lifeos action move <id>... --to <date>` | Moves one or several open Actions to another Do Date |
| `lifeos action move --backlog --to <date>` | Moves every open Action of the Backlog, as `today` lists it. One that waits stays |
| `lifeos action drop <id>...` | Drops one or several open Actions. Nothing is deleted |
| `lifeos action rename <id> '<title>'` | Changes its title |
| `lifeos action priority <id> <priority>` | Changes its priority |
| `lifeos action time <id> <time>` | Sets its time of day, such as `15:30`, `3pm`, or `'3:30 pm'`. `--no-time` in place of the time clears it |
| `lifeos action deadline <id> <date>` | Sets the last day on which doing it still counts. `--no-deadline` in place of the date clears it |
| `lifeos action note <id> '<text>'` | Writes its note, over any number of lines. `--file <path>` in place of the text reads a file, or stdin with `-`. `--append` adds a paragraph to what is there. `''` clears it |
| `lifeos action link <id> --project <id>` | Links it to a Project. `--no-project` unlinks it. Either takes it away from its Routine |
| `lifeos action neurobit <id> <neurobit-id>` | Sets the NeuroBit it puts to use. `--no-neurobit` in place of the id clears it |
| `lifeos action person <id> <person-id>` | Sets the Person it is about, from `lifeos person list`. `--no-person` in place of the id clears it |
| `lifeos action wait <id>` | Says that it waits for someone else since today, or since `--since <date>`. It leaves the Backlog and the day for `waiting` |
| `lifeos action resume <id>` | Says that it waits for no one, so that it is the user's to do again |
| `lifeos routine add-today <routine-id>` | Puts an Active Routine on today's list. `--priority <p>` sets the priority. A repeat adds nothing |

`action add` takes `--do <date>`, `--priority <p>` (default `p2`), `--time <time>`, `--deadline <date>`, `--note '<text>'` or `--note-file <path>`, `--project <id>`, `--neurobit <id>`, `--person <id>`, and `--topic <id>`, which can be repeated.

A priority is `urgent`, `scheduled`, `p1`, `p2`, `p3`, `p4`, `quick`, or `reminder`.

## Answers

`today` prints this. `waiting` has the same items, with a `null` `timing` and the day in `waiting_since`, whatever their `do_date`. `completed_today` has them with a `null` `timing`, and `starred` as before they were done.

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
      "deadline": "2027-01-15",
      "note": "- Ask Ana for the logs",
      "waiting_since": null,
      "priority": "p1",
      "completed_on": null,
      "dropped_on": null,
      "timing": "today",
      "starred": true,
      "project": { "id": "0198b1c2-1111-7a10-9c44-5a1f0e6b2d71", "title": "Open Fieldnote to customers" },
      "routine": null,
      "neurobit_id": null,
      "person": { "id": "0198b1c2-2222-7a10-9c44-5a1f0e6b2d71", "title": "Ana Silva" },
      "topic_ids": []
    }
  ],
  "waiting": [],
  "completed_today": []
}
```

- `action list` prints `from`, `to`, and `actions` by Do Date. Each has `project`, `routine`, `neurobit`, `person`, and `topics` with their titles, `starred` as in `today`, and no `timing`. To answer about some days, such as next week, use `--days-only`. One done or dropped on those days is listed too, whatever its `do_date`.
- `action show` prints one such `action`, and `passed_days`, the days it was planned for and that passed with it still open.
- Every change prints the changed `action`, with `project_id`, `routine_id`, `neurobit_id`, `person_id`, and `topic_ids`.
- `move` also prints `moved_from`, the Do Date it had. It is absent when the Action was on that day already.
- `complete`, `move`, and `drop` print `actions` in place of `action` when they changed several, or with `--backlog`. All of them change or none does, and the error names the one that could not. `--backlog` also prints `stayed`: Actions of a Routine that has another one on that day already.
- `projects` prints `projects`, each with `id` and `title`.

## Rules

- `lifeos undo` takes back `complete`, `move`, and `drop`, with the star, while it is the last change. [SKILL.md](../SKILL.md#undo) says when it can.
- Moving or dropping a Success Action before its day has passed takes its star away. The answer then has `star_lost_on` with that day. Tell the user, and when the Action is still to be one of the new day's three, offer `lifeos day star <id> --on <do_date>`. Done, or moved after its day, it keeps the star of that day.
- `action add` with `--time`, `--deadline`, `--note`, or `--topic` can add the Action and then fail. The error then says that the Action was added. Correct the command and run it again with `--id <action_id>`.
- Put details in the `note` and keep the title short. A plain `action note` replaces the note, so use `--append` to add to one.
- The `do_date` is when the user plans to do it, and the `deadline` is when it is too late. For "due Friday" or "by Friday", set the deadline, and ask or choose the Do Date by itself. Tell the user when an open Action has a `deadline` that is near, or a `do_date` after it.
- When the user has done their part and someone else has to answer, use `action wait`, not a move to another day. Set the Person too, because that says on whom it waits.
- When an Action is about a Person, link them with `--person`. Completing it logs no interaction. If the user did talk to them, offer to add one with `lifeos interaction add`.
- For an Action that is not on `today`, find its id with `lifeos search '<words>' --kind action`, also when it is done or dropped. [knowledge.md](knowledge.md) has its answer, and `action show` the rest of the Action. `action list` lists the ones of some days.
- An open Action of a day that has passed is in the Backlog. Move it to today when the user wants to do it now.
