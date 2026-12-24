# How LifeOS reads a date or a time

This page says what each way to write a date or a time means, in the app and in the `lifeos` command. The tests of both read the tables below, so the two always agree.

## Dates

A weekday, such as `Thursday`, is the first one from today on. On a Thursday it is today. `next Thursday` is the Thursday of next week, and a week starts on a Monday. So on a Monday, `Thursday` is three days away and `next Thursday` is ten. On a Sunday, `next Monday` is tomorrow, as `Monday` is.

A weekday never means a day that has passed.

| Today | Written | Read as |
| --- | --- | --- |
| 2027-01-28, a Thursday | `today` | 2027-01-28 |
| 2027-01-28, a Thursday | `tomorrow` | 2027-01-29 |
| 2027-01-28, a Thursday | `Thursday` | 2027-01-28 |
| 2027-01-28, a Thursday | `next Thursday` | 2027-02-04 |
| 2027-01-28, a Thursday | `Friday` | 2027-01-29 |
| 2027-01-28, a Thursday | `next Friday` | 2027-02-05 |
| 2027-01-28, a Thursday | `Wednesday` | 2027-02-03 |
| 2027-01-28, a Thursday | `next Wednesday` | 2027-02-03 |
| 2027-01-28, a Thursday | `mon` | 2027-02-01 |
| 2027-01-28, a Thursday | `next thurs` | 2027-02-04 |
| 2027-01-28, a Thursday | `2027-05-01` | 2027-05-01 |
| 2027-01-25, a Monday | `Monday` | 2027-01-25 |
| 2027-01-25, a Monday | `next Monday` | 2027-02-01 |
| 2027-01-25, a Monday | `Thursday` | 2027-01-28 |
| 2027-01-25, a Monday | `next Thursday` | 2027-02-04 |
| 2027-01-31, a Sunday | `tomorrow` | 2027-02-01 |
| 2027-01-31, a Sunday | `Sunday` | 2027-01-31 |
| 2027-01-31, a Sunday | `next Sunday` | 2027-02-07 |
| 2027-01-31, a Sunday | `Monday` | 2027-02-01 |
| 2027-01-31, a Sunday | `next Monday` | 2027-02-01 |
| 2027-12-31, a Friday | `tomorrow` | 2028-01-01 |
| 2027-12-31, a Friday | `Friday` | 2027-12-31 |
| 2027-12-31, a Friday | `Saturday` | 2028-01-01 |
| 2027-12-31, a Friday | `next Friday` | 2028-01-07 |
| 2028-02-28, a Monday | `tomorrow` | 2028-02-29 |
| 2028-02-28, a Monday | `Tuesday` | 2028-02-29 |
| 2028-02-28, a Monday | `Wednesday` | 2028-03-01 |
| 2027-02-28, a Sunday | `tomorrow` | 2027-03-01 |

A weekday can be cut to three letters or more, and capitals make no difference.

A day that its month does not have is never moved to a real one. Both say "February has no 31st", or "February 2027 has no 29th" when another year has that day.

The app also reads a date with the name of its month, such as "1 May 2027", "May 1", or "Sat, 1 May". Without a year it is the next such date, today included.

`lifeos` also reads `yesterday`, and `+2d` as two days after today. Which words it takes depends on what the day is for, so that a word for the wrong side of today is an error and not a wrong date. A full date works everywhere.

- **A day to plan for**, such as `action add --do`, `action move --to`, `action deadline`, `--target`, and `duo-cycle create --start`, takes every word but `yesterday`.
- **A day something was done**, which is `--on` of `action complete`, `tracker record`, `tracker clear`, and `interaction`, takes only `today` and `yesterday`.
- **Any other day**, such as `day show` or `--week`, may be past or coming. It takes every word but a weekday, because `monday` on a Tuesday could be meant either way.

## Times

| Written | Read as |
| --- | --- |
| `15:30` | 15:30 |
| `9:05` | 09:05 |
| `3pm` | 15:00 |
| `3 PM` | 15:00 |
| `3:30 pm` | 15:30 |
| `3.30pm` | 15:30 |
| `9 a.m.` | 09:00 |
| `12 am` | 00:00 |
| `12:15 p.m.` | 12:15 |

A bare `3` is not a time, because it could be morning or afternoon.
