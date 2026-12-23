# Trackers

Add `--prod --json` to each command. [SKILL.md](../SKILL.md) has the rules for all of them.

A **Tracker** is something the user records a value of each day, such as Sleep in hours. Its kind is `number`, `scale` (1 to 5), or `yes-no`, and never changes. Up to 8 are active. An archived one takes no new values and keeps its history.

| Command | Does |
| --- | --- |
| `lifeos tracker list` | Lists every Tracker with its id and today's value, the archived ones last |
| `lifeos tracker record <id> <value>` | Records today's value, over any that is there. `--on <date>` for an earlier day |
| `lifeos tracker clear <id>` | Removes today's value. `--on <date>` for an earlier day |
| `lifeos tracker values --from <date> --to <date>` | Lists every value of those days |
| `lifeos tracker summary --from <date> --to <date>` | Shows each Tracker's average, or its yes days, over those days |
| `lifeos tracker create '<name>' --kind <kind>` | Adds a Tracker. For a `number`, `--unit <unit>` and `--decimals <0-2>` (default 0) |
| `lifeos tracker rename <id> '<name>'` | Changes its name |
| `lifeos tracker move <id> <position>` | Moves an active Tracker to another place in the order, from 1 |
| `lifeos tracker archive <id>` | Hides it from new values |
| `lifeos tracker restore <id>` | Makes it active again, after the other active ones |

A value is a number such as `7.5` or `-2`, a scale point such as `4`, or `yes` or `no`. `values` and `summary` cover at most 366 days, both ends included.

## Answers

`tracker list` prints this. `value_today` is `null` when nothing is recorded today, and `position` is `null` for an archived Tracker.

```json
{
  "schema_version": 1,
  "date": "2027-01-11",
  "trackers": [
    {
      "id": "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71",
      "name": "Sleep",
      "kind": "number",
      "unit": "h",
      "decimals": 1,
      "archived": false,
      "position": 1,
      "version": 1,
      "value_today": "7.5"
    }
  ]
}
```

A value is always text, and the same text that `record` takes: `"7.5"`, `"4"`, or `"yes"`. `record` prints this, and `clear` prints it with a `null` `value`:

```json
{
  "schema_version": 1,
  "tracked_value": {
    "tracker": { "id": "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71", "name": "Sleep", "kind": "number", "unit": "h" },
    "date": "2027-01-11",
    "value": "7.5"
  }
}
```

- `values` prints `from`, `to`, and `values` by day, each like the `tracked_value` above. A day without a value is not in it.
- `summary` prints `from`, `to`, and `summaries`, each with its `tracker`, `days_recorded`, `average` (`null` for `yes-no`), and `yes_days` (`null` for the others). An average is only over the days with a value, so say how many there were.
- `create`, `rename`, `move`, `archive`, and `restore` print the `tracker` as it is now, without `value_today`.

## Rules

- Ask before you archive a Tracker or clear a value.
- `record` replaces the day's value and does not say what was there. When `tracker list` or `values` shows another one, tell the user what it was.
- Record what the user said. When the value does not fit, `record` exits 2 and says what does. Ask the user, and do not round it yourself.
- The kind, the unit, and the decimal places never change. Make sure of them with the user before `create`.
- When `record` or `clear` exits 3, run it again. A repeat does no harm.
- `lifeos` cannot delete a Tracker. Offer to archive it.
