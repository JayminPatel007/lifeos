# Glossary

PPV Pro terms that LifeOS code uses. Each term is the name in the UI and in code. Sources are in `docs/research/ppv-pro.md`.

- **Action**: one task you do on one day. "Action" is the word in the UI and in code. Do not call it a task.
- **Do Date**: the day you plan to do an Action. Every open Action has one.
- **Priority**: the kind and urgency of an Action. The values are Urgent, Scheduled, P1 to P4, Quick, and Reminder.
- **Backlog**: the timing of an open Action whose Do Date is before today.
- **Today**: the timing of an open Action whose Do Date is today.
- **Future**: the timing of an open Action whose Do Date is after today.
- **Focus Zone**: the daily dashboard. It lists today's and the backlog's open Actions, and the Actions completed today.
- **Alignment Zone**: the dashboard for direction. It shows Pillars, Life Aspirations, and their Goals, Projects, and Routines.
- **Pillar**: one of two to six core values, written as a word or a short phrase.
- **Purpose**: free text that states your life's purpose. It sits beside the Pillars at the top of the Alignment Zone and may be empty.
- **Pillars and Purpose**: the Purpose and the Pillars as one set. The app has exactly one, and you save it as a whole.
- **Life Aspiration**: an emotional, long-lived direction. It is active or inactive, and an active one needs at least one active Goal.
- **Goal**: a time-bound objective of 3 to 12 months under one Life Aspiration.
- **Project**: a time-bound piece of work, smaller than a Goal, that moves one Goal forward.
- **Routine**: a behavior you design and repeat under a Goal. Each time you do it is an Action.
- **Daily entry**: one day's record. It names what would make the day a success and ends with a reflection. There is one per date, and a day you never wrote in is empty.
- **Success Action**: one of up to three of the day's Actions that would make the day a success. You star it in the Focus Zone. It keeps its star when done and loses it when moved to another day.
- **Reflection**: free text at the end of a daily entry about how the day went. It may be empty.
- **Week**: Monday to Sunday, named by its Monday.
- **DuoCycle**: eight weeks that start on a Monday you pick and commit to one to three priorities. DuoCycles never overlap. One is current when today falls inside it. It replaces monthly and quarterly reviews.
- **DuoCycle priority**: one answer to "what would make this DuoCycle a success". It is a title with an optional Goal, and it can be marked achieved. The priorities lock when the DuoCycle's second week begins. After that only whether each is achieved can change.
- **Weekly review**: one week's look back and check of the system. It has the five review steps, free-text notes, and a **Complete** button. A complete review is read-only until you reopen it. There is one per week, and a week you never reviewed is empty.
- **Review step**: one item of the weekly review's checklist, which you check off. The five steps, in order, are: reflect on your Pillars, check Life Aspirations with no active Goal, check Projects with no next Action, review this DuoCycle's priorities, and plan next week.
- **Week roll-up**: what a weekly review looks back on, computed on every read and never stored. For each day of the week it shows how many Actions were completed that day, the day's success Actions and whether each is done, and the reflection. It also counts the active Life Aspirations with no active Goal and the Active Projects with no open Action, and names the DuoCycle week, if any.
- **Annual review**: one calendar year's reflection on the past year and plan for the next. It has three free-text fields, **Highlights**, **Lessons**, and **Next year's focus**, each up to 10,000 characters, and a **Complete** button. A complete review is read-only until you reopen it. There is one per year from 1 to 9999, and a year you never reviewed is empty.
- **Year roll-up**: what an annual review looks back on, computed on every read and never stored. It counts the Actions completed on a day of the year, lists the Completed Goals whose target date falls in the year, lists each DuoCycle that starts in the year with how many of its priorities are achieved, counts the complete weekly reviews out of the year's weeks, and counts the year's Notables by kind. A Goal keeps no completion date, so its target date places it in a year. A week belongs to the year of its Monday, so a year has 52 or 53 weeks.
- **Topic**: a subject that Goals, Actions, NeuroBits, and People link to, such as "Running". It has a title of 1 to 60 characters, unique when case is ignored, and an optional description. Topics are flat. An Action, a Goal, a NeuroBit, or a Person links to 0 to 5 Topics, beside an Action's Project or Routine. The Topic list shows how many of each kind link to each Topic.
- **Topic page**: everything linked to one Topic, computed on every read and never stored. It shows the linked Goals with their status, the open linked Actions, the linked Actions completed in the 30 days that end today, the linked NeuroBits of every kind, and the linked People with the date of their last interaction.
- **NeuroBit**: one item in the Knowledge Zone's single collection, in one of three kinds: Media (a video, podcast, course, or book), a Note from your own thinking, or a Document kept as an external resource. It has a title, an optional http or https URL, an optional body, and 0 to 5 Topics. Its kind is fixed when it is created.
- **Media stage**: where a Media NeuroBit is in the media pipeline: Plan, Viewing, or Completed. Plan moves to Viewing or straight to Completed, Viewing moves to Completed, and Completed moves back to Viewing to rewatch. Nothing returns to Plan. New Media starts in Plan.
- **Rating**: 1 to 5 stars on a Completed Media NeuroBit. It is optional, only Completed Media has one, and moving back to Viewing clears it.
- **Person**: someone you keep in touch with. A Person has a name of 1 to 80 characters, which two people may share, an optional note, and 0 to 5 Topics. Their page shows the note, the Topics, and every interaction with them, newest first. The Topic page and the People list show each Person with the date of their last interaction.
- **Interaction**: one time you were in touch with a Person: a date and a short note, which may be empty. It belongs to one Person. You can add and edit an interaction, but never delete it.
- **Notable**: a mark that says an Action, Goal, Project, NeuroBit, or Person mattered. You mark it on a day, and it belongs to that day's year. It has an optional one-line note of at most 200 characters, which you can edit. An item is Notable at most once. Unmarking removes the mark, and marking it again later puts it in the new day's year.
- **Remembrance**: the Notables of one year, in the Knowledge Zone, newest first. Each shows its item's kind and title, the day it was marked, and its note. It is part of the reflection for the reviews.
