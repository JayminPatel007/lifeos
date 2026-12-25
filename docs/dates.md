# How LifeOS reads a date or a time

This page says what each way to write a date or a time means, in the app and in the `lifeos` command. The tests of both read the tables below, so the two always agree.

## Dates

A weekday, such as `Thursday`, is the first one from today on. On a Thursday it is today. `next Thursday` is the Thursday of next week, and a week starts on a Monday. So on a Monday, `Thursday` is three days away and `next Thursday` is ten. On a Sunday, `next Monday` is tomorrow, as `Monday` is.

A weekday never means a day that has passed. Only **Go to** looks back, as its own section below says.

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
| 2027-01-28, a Thursday | `in 10 days` | 2027-02-07 |
| 2027-01-28, a Thursday | `in 3 weeks` | 2027-02-18 |
| 2027-01-28, a Thursday | `In 1 week` | 2027-02-04 |
| 2027-01-28, a Thursday | `in a week` | 2027-02-04 |
| 2027-01-28, a Thursday | `in a day` | 2027-01-29 |
| 2027-01-28, a Thursday | `in 0 days` | 2027-01-28 |
| 2027-01-28, a Thursday | `in 999 weeks` | 2046-03-22 |
| 2027-12-31, a Friday | `in 2 weeks` | 2028-01-14 |
| 2028-02-28, a Monday | `in 2 days` | 2028-03-01 |
| 2027-01-28, a Thursday | `in 1000 days` | no date |
| 2027-01-28, a Thursday | `in a month` | no date |
| 2027-01-28, a Thursday | `in 2 months` | no date |
| 2027-01-28, a Thursday | `in two weeks` | no date |
| 2027-01-28, a Thursday | `in -3 weeks` | no date |
| 2027-01-28, a Thursday | `in 1.5 weeks` | no date |
| 2027-01-28, a Thursday | `in 3` | no date |
| 2027-01-28, a Thursday | `3 weeks` | no date |

`in 10 days` and `in 3 weeks` count from today, so a week from now is the same weekday. The number is in digits, up to 999, or `a` for one. More than that is most likely a slip. `day` or `days` makes no difference. Months are not read, because they are not all as long, and a month from 31 January could be two different days.

A weekday can be cut to three letters or more, and capitals make no difference.

A day that its month does not have is never moved to a real one. Both say "February has no 31st", or "February 2027 has no 29th" when another year has that day.

The app also reads a date with the name of its month, such as "1 May 2027", "May 1", or "Sat, 1 May". Without a year it is the next such date, today included.

`lifeos` also reads `yesterday`, and `+2d` as two days after today, the same as `in 2 days`. Which words it takes depends on what the day is for, so that a word for the wrong side of today is an error and not a wrong date. A full date works everywhere.

- **A day to plan for**, such as `action add --do`, `action move --to`, `action deadline`, `--target`, and `duo-cycle create --start`, takes every word but `yesterday`.
- **A day something was done**, which is `--on` of `action complete`, `tracker record`, `tracker clear`, and `interaction`, takes only `today` and `yesterday`.
- **Any other day**, such as `day show` or `--week`, may be past or coming. It takes every word but a weekday, because `monday` on a Tuesday could be meant either way.

## In Go to

**Go to**, under the title of Day and of Week in the app, is for looking at a day, and most often one that has passed. So a date that could be either is the last one that there was, today included, and the next one is offered under it. Return opens the first of them. The field shows each with its weekday, and with its year when that is another one.

- **A date without a year**, such as `18 July`, is the last one, then the next one.
- **A weekday** is the last such day, then the next one.
- **`last` and a weekday** is that day of last week, as `next` is that day of next week. When there was one since, it is offered too.
- **A month**, such as `July` or `July 2026`, is its first day.
- **`yesterday`** is read too, and all other words mean what they mean above.

On 2027-01-28, a Thursday:

| Typed | First | Then |
| --- | --- | --- |
| **18 July** | 2026-07-18 | 2027-07-18 |
| **20 Jan** | 2027-01-20 | 2028-01-20 |
| **28 Jan** | 2027-01-28 | 2028-01-28 |
| **Sat, 18 July** | 2026-07-18 | 2027-07-18 |
| **18 July 2025** | 2025-07-18 | |
| **2025-07-18** | 2025-07-18 | |
| **29 Feb** | 2024-02-29 | 2028-02-29 |
| **July** | 2026-07-01 | 2027-07-01 |
| **July 2025** | 2025-07-01 | |
| **Thursday** | 2027-01-28 | 2027-02-04 |
| **Friday** | 2027-01-22 | 2027-01-29 |
| **Monday** | 2027-01-25 | 2027-02-01 |
| **last Thursday** | 2027-01-21 | |
| **last Friday** | 2027-01-22 | |
| **last Tuesday** | 2027-01-19 | 2027-01-26 |
| **next Thursday** | 2027-02-04 | |
| **yesterday** | 2027-01-27 | |
| **tomorrow** | 2027-01-29 | |
| **in 3 weeks** | 2027-02-18 | |

## In a new Action

The New Action field of the app takes a day, a time, and a deadline out of the title, and shows them in the field before Return adds the Action. A click on them keeps the words in the title. For a title that repeats, it offers [a Routine](#something-that-repeats). The `lifeos` command does not read titles. It has `--do`, `--time`, and `--deadline`.

A word that is taken by mistake changes what you wrote, and a day that is left in the title is easy to see. So only this is read:

- **At the end of the title**, a day, a time, or both in either order, written as on this page. An "on" before the day and an "at" before the time go with them.
- **Before the end**, one time after "at", unless the end has a day or a time.
- **At the very end**, after those, "by" and a day, which is the deadline. [A deadline](#a-deadline) has more on it.

The words stay in the title when:

- The word before them needs them, such as "until", "for", "every", "this", "the", or "in", or they belong to "every other" or "every 2nd", or there is only a dash between.
- It counts from today, such as "in 3 weeks". "Finish the course in 3 weeks" says how long the course may take, and "Call the dentist in 3 weeks" says when, and only you know which. **Move to** and the other date fields read it.
- There are two days or two times, as in a list or a range.
- It is one word with a capital after another word with a capital, as in "Freaky Friday". The first word of the title does not count, and an "on" before the day or a time after it makes it a day.
- They are in quotes.
- The day has passed, or its month does not have it.
- Nothing else would be left, or only "Plan", "Prepare", or "Review".
- It is `sat`, `sun`, or `wed`, which are words of their own. After "on" or "by" they are days.

On 2027-01-28, a Thursday:

| Typed | Title | Day | Time |
| --- | --- | --- | --- |
| "Call the bank tomorrow" | "Call the bank" | 2027-01-29 | none |
| "Call the bank today" | "Call the bank" | 2027-01-28 | none |
| "Send the invoice monday" | "Send the invoice" | 2027-02-01 | none |
| "Send the invoice on Monday" | "Send the invoice" | 2027-02-01 | none |
| "Send the invoice next friday" | "Send the invoice" | 2027-02-05 | none |
| "Dentist Friday" | "Dentist" | 2027-01-29 | none |
| "Mum arrives 12 March" | "Mum arrives" | 2027-03-12 | none |
| "Mum arrives on Sat, 1 May 2027" | "Mum arrives" | 2027-05-01 | none |
| "Renew the lease 2027-05-01" | "Renew the lease" | 2027-05-01 | none |
| "Dentist at 16:30" | "Dentist" | none | 16:30 |
| "Dentist 3.30 pm" | "Dentist" | none | 15:30 |
| "Dentist friday 9 am" | "Dentist" | 2027-01-29 | 09:00 |
| "Dentist at 3pm on friday" | "Dentist" | 2027-01-29 | 15:00 |
| "Dinner with Priya Friday 8pm" | "Dinner with Priya" | 2027-01-29 | 20:00 |
| "Call Priya on Monday" | "Call Priya" | 2027-02-01 | none |
| "Call Priya about the crash at 12:00 urgent" | "Call Priya about the crash urgent" | none | 12:00 |
| "Watch Freaky Friday on 1 May" | "Watch Freaky Friday" | 2027-05-01 | none |
| "Brunch on sun" | "Brunch" | 2027-01-31 | none |
| "Read chapter 1 2:00" | "Read chapter 1" | none | 02:00 |
| "Read Friday Night Lights" | "Read Friday Night Lights" | none | none |
| "Plan May budget" | "Plan May budget" | none | none |
| "Watch Freaky Friday" | "Watch Freaky Friday" | none | none |
| "Buy a USA Today" | "Buy a USA Today" | none | none |
| "Watch “Dinner on Friday”" | "Watch “Dinner on Friday”" | none | none |
| "Water the plants every monday" | "Water the plants every monday" | none | none |
| "Stretch every day 7 am" | "Stretch every day" | none | 07:00 |
| "Stand-up every weekday at 9:30" | "Stand-up every weekday" | none | 09:30 |
| "Stand-up at 9:30 every weekday" | "Stand-up every weekday" | none | 09:30 |
| "Pay rent every 1st 9am" | "Pay rent every 1st" | none | 09:00 |
| "Run every wed fri 6pm" | "Run every wed fri" | none | 18:00 |
| "Mow the lawn every other friday" | "Mow the lawn every other friday" | none | none |
| "Mow the lawn every 2nd friday 9am" | "Mow the lawn every 2nd friday 9am" | none | none |
| "Call every client friday" | "Call every client" | 2027-01-29 | none |
| "Finish the course in 3 weeks" | "Finish the course in 3 weeks" | none | none |
| "Call the dentist in a week 3pm" | "Call the dentist in a week" | none | 15:00 |
| "Write the plan for tomorrow" | "Write the plan for tomorrow" | none | none |
| "Ask about this friday" | "Ask about this friday" | none | none |
| "Book the hall thursday or friday" | "Book the hall thursday or friday" | none | none |
| "Book the hall thursday friday" | "Book the hall thursday friday" | none | none |
| "Party 5 pm - 7 pm" | "Party 5 pm - 7 pm" | none | none |
| "Party from 5 pm to 7 pm" | "Party from 5 pm to 7 pm" | none | none |
| "Plan tomorrow" | "Plan tomorrow" | none | none |
| "Friday" | "Friday" | none | none |
| "at 5 pm" | "at 5 pm" | none | none |
| "Get some sun" | "Get some sun" | none | none |
| "Pay the bill 31 Feb" | "Pay the bill 31 Feb" | none | none |
| "Sort photos 2026-05-01" | "Sort photos 2026-05-01" | none | none |
| "Renew passport March 2027" | "Renew passport March 2027" | none | none |
| "Run 5.30" | "Run 5.30" | none | none |
| "Ask who I am" | "Ask who I am" | none | none |
| "Compare the logs at 9:00 and at 10:00 again" | "Compare the logs at 9:00 and at 10:00 again" | none | none |

A name that looks like a day or a time, such as "Read John 3:16", is still taken. The field shows it, and a click puts it back.

### A deadline

"by" and a day at the end of a title is the last day on which doing it still counts. It says nothing about when you plan to do it. So the Do Date is the day that is written before "by", or else the open day, as for any other Action. When that is after the deadline, the row shows the deadline at once.

What is before "by" is then read as a title of its own. When a day in it has to stay, the deadline is still read.

All the words stay in the title when:

- Something follows the deadline, such as a time or a priority. A deadline is a whole day, so "by friday 5pm" cannot be kept as you wrote it. A priority is never read from a title, because it is chosen beside it. "p1" is a word like any other, so "by 31 jan p1" does not end with a day.
- The day has passed, or its month does not have it.
- It counts from today, or it is in quotes, as with a day to plan for.
- Nothing would be left, or what is left needs more words, such as "Write it before or".

On 2027-01-28, a Thursday:

| Typed | Title | Day | Time | Deadline |
| --- | --- | --- | --- | --- |
| "File the tax return by 31 jan" | "File the tax return" | none | none | 2027-01-31 |
| "Send the draft by friday" | "Send the draft" | none | none | 2027-01-29 |
| "Send the draft By Friday" | "Send the draft" | none | none | 2027-01-29 |
| "Send the draft by next friday" | "Send the draft" | none | none | 2027-02-05 |
| "Send the draft by today" | "Send the draft" | none | none | 2027-01-28 |
| "Send the draft by sun" | "Send the draft" | none | none | 2027-01-31 |
| "Renew the lease by Sat, 1 May 2027" | "Renew the lease" | none | none | 2027-05-01 |
| "Call Sam friday by 31 jan" | "Call Sam" | 2027-01-29 | none | 2027-01-31 |
| "Call Sam friday 3pm by 31 jan" | "Call Sam" | 2027-01-29 | 15:00 | 2027-01-31 |
| "Call Sam at 3pm by friday" | "Call Sam" | none | 15:00 | 2027-01-29 |
| "Call Sam on monday by friday" | "Call Sam" | 2027-02-01 | none | 2027-01-29 |
| "Hand the form in by friday" | "Hand the form in" | none | none | 2027-01-29 |
| "Plan by friday" | "Plan" | none | none | 2027-01-29 |
| "Write the plan for tomorrow by friday" | "Write the plan for tomorrow" | none | none | 2027-01-29 |
| "Book the hall thursday or friday by monday" | "Book the hall thursday or friday" | none | none | 2027-02-01 |
| "Read the book by Sam by friday" | "Read the book by Sam" | none | none | 2027-01-29 |
| "File the tax return by 31 jan p1" | "File the tax return by 31 jan p1" | none | none | none |
| "Send the draft by friday 5pm" | "Send the draft by friday 5pm" | none | none | none |
| "Send the draft by 5pm" | "Send the draft by 5pm" | none | none | none |
| "Call Sam by 31 jan friday" | "Call Sam by 31 jan friday" | none | none | none |
| "Send the draft by friday or monday" | "Send the draft by friday or monday" | none | none | none |
| "Send the draft before or by friday" | "Send the draft before or by friday" | none | none | none |
| "Send the draft by 2027-01-27" | "Send the draft by 2027-01-27" | none | none | none |
| "Pay the bill by 31 Feb" | "Pay the bill by 31 Feb" | none | none | none |
| "Finish the course by march" | "Finish the course by march" | none | none | none |
| "Finish the course by in 3 weeks" | "Finish the course by in 3 weeks" | none | none | none |
| "Watch “Home by Friday”" | "Watch “Home by Friday”" | none | none | none |
| "by friday" | "by friday" | none | none | none |

"Drop by friday" can mean a visit, and is still taken as a deadline. The field shows it, and a click puts it back.

### Something that repeats

An Action is done once, and a Routine is what repeats. So "every" and its days are not read as a day of the Action. When a title ends with them, the field has **Make it a Routine**, which opens New Routine with the title and the days filled in. Until you create that, the title stays in New Action. Return adds an Action with those words in its title, because they may only be its name.

It is offered for days that a Routine can have:

- One or more weekdays, "every day", or "every weekday", which is Monday to Friday.
- A day of the month with its ending, as in "every 1st", "every 1st of the month", and "every month on the 1st". A bare number could count anything.

A time may be there too. Return adds the Action at that time, as for any other title, and the field shows it. A Routine has no time, so it stays in the title of the Routine, where you see it.

Nothing is offered for any other "every", because a Routine would come on wrong days or lose a word: every 2 weeks, every other Friday, a year, a morning, a range, or an end. It is also not offered when "every" is there twice, when nothing would be left, or when what is left needs more words. `lifeos routine create` has `--days` and `--month-day`.

| Typed | Title of the Routine | Days |
| --- | --- | --- |
| "Water the plants every sunday" | "Water the plants" | Sun |
| "Water the plants Every Sunday" | "Water the plants" | Sun |
| "Water the plants, every sunday" | "Water the plants" | Sun |
| "Do the laundry every wed" | "Do the laundry" | Wed |
| "Run every monday and thursday" | "Run" | Mon, Thu |
| "Run every mon, wed, and fri" | "Run" | Mon, Wed, Fri |
| "Run every fri wed mon" | "Run" | Mon, Wed, Fri |
| "Run every tue/thu" | "Run" | Tue, Thu |
| "Stretch every day" | "Stretch" | every day |
| "Clear the inbox every weekday" | "Clear the inbox" | Monday to Friday |
| "Pay rent every 1st" | "Pay rent" | every month on day 1 |
| "Pay rent every 1st of the month" | "Pay rent" | every month on day 1 |
| "Pay rent every month on the 1st" | "Pay rent" | every month on day 1 |
| "Pay rent every month on 15th" | "Pay rent" | every month on day 15 |
| "Send the invoices every 31st" | "Send the invoices" | every month on its last day |
| "Stand-up every weekday at 9:30" | "Stand-up at 9:30" | Monday to Friday |
| "Stand-up at 9:30 every weekday" | "Stand-up at 9:30" | Monday to Friday |
| "Stretch every day 7 am" | "Stretch 7 am" | every day |
| "Turn the heating on every friday" | "Turn the heating on" | Fri |
| "Review every friday" | "Review" | Fri |
| "Mow the lawn every 2 weeks" | none | none |
| "Mow the lawn every other friday" | none | none |
| "Mow the lawn every second friday" | none | none |
| "Mow the lawn every 2nd friday" | none | none |
| "Mow the lawn every 3rd day" | none | none |
| "Mow the lawn every 1st monday of the month" | none | none |
| "Mow the lawn every monday in may" | none | none |
| "Mow the lawn every monday until 1 May" | none | none |
| "Mow the lawn every monday by friday" | none | none |
| "Mow the lawn every monday or friday" | none | none |
| "Mow the lawn every monday to friday" | none | none |
| "Mow the lawn every mon-fri" | none | none |
| "Mow the lawn every mon - fri" | none | none |
| "Mow the lawn every monday and" | none | none |
| "Mow the lawn every monday, every friday" | none | none |
| "Mow the lawn every monday 9am and friday" | none | none |
| "Mow the lawn every week" | none | none |
| "Mow the lawn every weekend" | none | none |
| "Mow the lawn every month" | none | none |
| "Mow the lawn on the 1st of every month" | none | none |
| "Meditate every morning" | none | none |
| "Pay the premium every year" | none | none |
| "Pay the premium every 1 May" | none | none |
| "Pay the premium every 32nd" | none | none |
| "Pay the premium every 5" | none | none |
| "Stretch every day at 9" | none | none |
| "Prepare for every monday" | none | none |
| "Run almost every day" | none | none |
| "Water every plant every sunday" | none | none |
| "Read “Alone Every Day”" | none | none |
| "Join the every day club" | none | none |
| "every sunday" | none | none |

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
