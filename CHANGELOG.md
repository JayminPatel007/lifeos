# Changelog

What changed for someone who uses LifeOS, newest first. Versions follow [Semantic Versioning](https://semver.org), and the layout follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). [GLOSSARY.md](GLOSSARY.md) defines the terms.

## [Unreleased]

## [1.7.0] - 2026-12-26

### Added

- A **command palette** opens with ⇧⌘P, or with **Command Palette…** in the View menu. Type a few letters, such as “week” or “new r”, and press Return. It goes to every screen, opens **End of day** and the reviews, starts a new record, searches, and changes the theme and the size. Each command shows its shortcut. Escape closes it, and the cursor is back where it was. Everyday words work too: “add a book” finds **New NeuroBit**, “talk” **Log an interaction…**, and “hide” zen mode. ([#281])
- The command palette also changes the selected Actions in **Day**: complete, star, move to today, tomorrow, or next Monday, mark as waiting, and drop. Select one, press ⇧⌘P, type “tom”, and press Return to move it to tomorrow. The row says how much is planned on that day, such as “13 planned”. With several selected, it changes all of them. ⌘Z takes it back. ([#282])
- The command palette finds **Goals and open Actions** by their titles too, under the commands. Type “street party” and press Return to go to that Goal, which is then selected. The next ⇧⌘P starts with what you can do to it, such as **Complete** and **Drop**. ([#290])
- Some commands of the palette ask for one more thing, and you type the answer in the same field. **New Project…** asks which Goal, **New Goal…** which Life Aspiration, and **Log an interaction…** with whom. **Move to a date…**, **Move all in the Backlog…**, **Move all still open…** while **End of day** is open, and **Go to a date…** take a date such as “friday” or “18 July”, and show how it was read before you press Return. **Set priority…** lists the priorities, and **Set project…** the Projects with their Goals. ([#291], [#292])
- **Zen mode** hides the navigation bar and the time strip, and in **Day** also the Goal cards, the curves, and the footer, so that only the list of the day is left. Turn it on with “zen” in the command palette, or with **Zen Mode** in the View menu. Escape leaves it. What you typed in the footer is saved first, and the app always starts without it.
- **Shortcut hints**: after you do something with the mouse or the command palette that has a shortcut, a line at the top says so, such as “Next time: ⌘4 opens Knowledge”. The same one shows at most once in ten minutes. It is the first **extension**, a part of the app that you can switch off, with **Extensions…** in the app menu or the command palette. ([#289])
- LifeOS **backs up your data every day** by itself, the first time that its server runs that day. **Back Up Now** in the menu bar icon makes a backup at any time, while you keep working. The menu says when the last one was made, or why it failed, and **Show Backups** opens the folder. The icon turns into the warning triangle when backups fail and the newest is more than 3 days old. [Backups](docs/releasing.md#backups) has the details.
- **Restore** in the menu bar icon goes back to a backup, without a terminal. It lists the ten newest, and **Choose a File…** takes any other. LifeOS asks first, saves what you typed, and backs up what you have now, so that you can come back to it. If something goes wrong, your data is as it was. [Restore a backup](docs/releasing.md#restore-a-backup) has the details, and [Move to another Mac](docs/releasing.md#move-to-another-mac) uses it.
- **Also Copy Backups To…** in the menu bar icon keeps a second copy of every backup in a folder that you choose, such as one in iCloud Drive or on another disk, so that a failed disk does not take your data and the backups together. The menu says how new the copies are, and why when they are behind. LifeOS does not encrypt the files. [A second copy](docs/releasing.md#a-second-copy) has the details.
- **`lifeos backup`** does the same from the command line: `create` makes a backup, `list` lists them, and `restore <id>` goes back to one. A restore always asks you on the screen first, also when an AI agent runs it, and no flag skips that. [From the command line](docs/releasing.md#from-the-command-line) has the details.
- The command palette has **Back up now** and **Restore a backup…**, which lists your backups. Type “yesterday” or “fri” to find one. LifeOS asks before it goes back, as from the menu bar icon.
- Raycast has **Back Up Now**, and **Restore Backup** with a list of the backups. LifeOS asks on the screen before it restores one, as always. Install the Raycast extension again to get them.
- Your **Guiding Principles** are shown as **Markdown**: headings, lists, quotes, and the [extended syntax](https://www.markdownguide.org/extended-syntax/), such as tables, task lists, footnotes, ==highlight==, and `:tent:` for ⛺. Write it with **Edit**, or with `lifeos principles edit`. A line break stays a line break. Text can now be selected one paragraph at a time, and an image shows as a link.
- Raycast has **Guiding Principles**, which shows your page with its Markdown. Install the Raycast extension again to get it.

### Changed

- **End of day** closes with one button, **Done**, or with ⌘Return while you are still in the text. Before, **Close** and **Save reflection** stood side by side, although both saved it. ([#286])
- While **End of day** or the weekly review is open, the footer shows only its title. Before, the Trackers, the reflection, and the steps of the review were there twice, which looked like two lists. What you typed in the footer is saved and goes on in **End of day**, and a click on the title closes it. ([#287])
- “Not saved yet” shows only when a text could not be saved, or waits for the server. Before, it also showed while you typed a reflection, weekly notes, or a review, which save by themselves when you leave them. ⌘S now saves them at once too, and says “Saved”. ([#286])
- The button on the page of a Life Aspiration says what it is about: **Make Life Aspiration inactive**, and later **Make Life Aspiration active**. Before, **Make inactive** looked as if it were about the selected Goal. The message names it too, such as “‘Health that lasts’ is inactive, and 2 Routines stop with it”. ([#285])
- When a Life Aspiration has no Goal left, the list that “1 to fix” opens has **Make Life Aspiration inactive** beside **Add a Goal**. So do the lists of the weekly review and **Needs attention** in **DuoCycle**. ⌘Z takes it back there too. ([#284])
- The footer of an active Goal has room for how the Goal is going, such as “Sleep 7.0 h, average of 19 days in the last 4 weeks”, which eight buttons cut off before. **Add a Project** and **Add a Routine** are in its **⋯** menu now. When a Goal has nothing under it yet, **Add a Project** stays in the footer as its next step. ([#288])
- Search finds **Goals, Projects, and Life Aspirations** by name, and a Life Aspiration also by why it matters. Each says how it stands, such as “Goal, dropped”, and a click or Return opens it on the page of its Life Aspiration, scrolled into sight. This is so in the app, `lifeos search`, and **Search Knowledge** in Raycast. `lifeos search` has them as the kinds `aspiration`, `goal`, and `project`, with their `status`. Install the Raycast extension again to see them there. ([#283])
- Going back to a backup with `scripts/deploy.sh <version> <backup>` refuses a file that is not a backup of LifeOS, and one from a newer LifeOS. Before, a dump of another database gave you an empty LifeOS. The old and the new data now change places in one step, so a restore that is stopped halfway leaves one of the two, complete.
- Each new backup is read in full before it is kept, and only your user account can open the file.

## [1.6.0] - 2026-12-25

### Added

- Your **Guiding Principles** have a page of their own: one long text to read in the morning, set for reading, with **Edit**. It opens from **Overview**, beside the Pillars, and from **Day** with the compass in its header. It keeps your line breaks and paragraphs. `lifeos principles show` reads it, and `lifeos principles edit` writes it. ([#270])
- A DuoCycle that is over has a review: one text beside its priorities, with **Complete** and **Reopen**. The annual review shows it with that DuoCycle, and search finds it. `lifeos duo-cycle review` has `show`, `edit`, `complete`, and `reopen`, and Raycast opens the ones that a search finds. ([#268])
- Trackers goes back to the weeks of your earlier DuoCycles, with **Earlier DuoCycle** and **Later DuoCycle** over its table. ([#262])
- The annual review lists the Goals that you dropped that year, under “Goals dropped”. LifeOS now keeps the day you drop a Goal. A Goal that you dropped before this version is in the year of its target. `lifeos annual-review show` has them too, as `goals_dropped` with `--json`. ([#263])
- **Week** marks an Action that waits for someone with the hourglass, today and on coming days, so that you can ask again in time. Point at it to read on whom and since when, such as “waiting on Priya Nair since 20 Jan”. VoiceOver says it too. ([#269])
- When the title of a new Action ends with how often, such as “Pay rent every 1st” or “Water the plants every Sunday”, New Action offers **Make it a Routine**. That opens **New Routine** with the title and the days filled in. Return still adds one Action. [How LifeOS reads a date or a time](docs/dates.md#something-that-repeats) says which days it knows. ([#256])
- New Action reads “by” and a day at the end of the title as the deadline, such as “File the tax return by 31 Jan”. The field shows it before you press Return, and a click on it keeps the words. A day to do it can be before that, as in “Call Sam Friday by 31 Jan”. [How LifeOS reads a date or a time](docs/dates.md#a-deadline) has the rule. ([#260])
- **Move to** and every other field for a coming date read “in 3 weeks”, “in 10 days”, and “in a week”, and so does `lifeos`, as in `--to 'in 3 weeks'`. In the title of a new Action the words stay, because “Finish the course in 3 weeks” may say how long it takes. ([#261])
- A Routine can do without a Goal, such as “Take the bins out” every Tuesday. Leave **Goal** empty in **New Routine**, or `--goal` out of `lifeos routine create`. It comes on its days like any other, and its Actions are upkeep. **Upkeep** in the **Overview** of the Alignment Zone lists these Routines, to add, edit, pause, and drop them. ([#257])
- You can drop a Routine that you let go, instead of pausing it for good. It keeps what you did and no longer comes, its open Actions are dropped too, and **Undo ⌘Z** brings all of it back. `lifeos routine drop <id>` and Raycast can do it as well. ([#259])
- A Life Aspiration can be put away with **Make inactive** on its page, or with `lifeos aspiration status <id> inactive`. It then asks for nothing: no count on its tab, no card in **Day**, and nothing in **Needs attention** or a review. Its Goals keep their status and its Routines stand still, until **Make active** or ⌘Z brings it back. ([#258])

### Changed

- Under **Today a success if**, Actions with a time come first, by time, so that 09:00 moves an Action up. The success Actions of a day in **Week** and in the **Today** widget of Raycast have the same order. Everything else keeps its order by priority. ([#255])
- The Tracker bars of the annual review say what they stand for when you point at one, such as “March, 1 of 2 days”, and VoiceOver reads them. A month with a value on fewer than 7 days has a paler bar. `lifeos annual-review show --json` has the days as `month_days`. ([#252])
- **Week** says under **Open review** that a weekly review has notes, such as “Notes” or “Notes, 1 reflection”. Before, it counted only the reflections, so a review with notes looked empty. ([#250])
- A week that is over no longer says “1 to fix” in **Week** and in its review, because that count is of today. When you complete the review it goes with the end of the week, and otherwise one week later, so that you can still do the review on a Monday. `lifeos weekly-review show` leaves the counts out too, and with `--json` it has `asks_for_fixes`. ([#251])
- A Goal’s card in **Day** is no longer amber when the Goal has something planned later this week. It says “Nothing today, next on Sat”, so that moving an Action to Saturday does not ask for it back. ([#253])
- While you have no active Project, the Project list of New Action says “A Project links an Action to a Goal”, and has **Add a Project** under each Goal. The new Project is chosen for the Action, and what you typed stays. Without a Goal, the list leads to adding one. ([#254])
- A week with hundreds of Actions opens faster, in about 0.12 s and not 0.2 s with 200 of them.
- `lifeos tracker record` says which value it replaced: “Recorded "Sleep" on 2027-01-28: 7 h. It was 7.4 h.” With `--json` that is `replaced_value`. The same value again replaces nothing. ([#249])

### Fixed

- In the **Alignment Zone**, the tabs scroll along when the name or the count of the current one gets longer. Before, the “1 to fix” that appeared beside the last Life Aspiration was cut in half. ([#248])

## [1.5.0] - 2026-12-25

### Added

- `lifeos completions zsh` prints the script that completes the commands with Tab, also for bash and fish. The [README](README.md#use-the-command-line) says where to put it. ([#221])
- `lifeos undo` takes back the last change that `lifeos` made: Actions it completed, moved, or dropped, a Goal or a Project it dropped, or a DuoCycle it removed. It does nothing when something changed since. `lifeos action move` says which day the Action came from. ([#215])
- `lifeos action complete`, `move`, and `drop` take several ids, and `lifeos action move --backlog --to today` moves the whole Backlog. All of them change, or none does. ([#214])
- `lifeos` takes the start of an id, such as `lifeos action complete 0198b1c2`, when only one thing has it. When several do, it lists them and changes nothing. ([#213])
- `lifeos action show <id>` shows one Action with all it has: its star, note, links, and the days it was planned for before. It finds one of any day. ([#216])
- **Year** has a line of **Fixed dates**: Actions with the priority Scheduled, and deadlines. ([#207])
- A Goal and a Routine can start on a later day. The Goal becomes active by itself on it, also when LifeOS was closed that day, and nothing comes before it. `lifeos goal` and `lifeos routine` have `--starts` too. ([#204])
- **Needs attention** and the weekly review name an active Routine that comes on no day by itself and was not done for four weeks, with **Set days**. `lifeos routine` shows the day a Routine was created. ([#197])
- **Plan next week** in the weekly review leads there, and says how many Goals have nothing planned in it. ([#198])
- The weekly review has **What you did**, the Actions you finished in the week, by Goal and with their days. ([#201])
- A DuoCycle that is over opens from **Year**, the annual review, and **Last DuoCycle**, with its priorities and which of them you achieved. ([#233])
- A DuoCycle that has not begun can move to another Monday or be removed, in its form, or with `lifeos duo-cycle move` and `remove`. ⌘Z brings a removed one back with its priorities. ([#209])
- You can plan any number of DuoCycles ahead. **Year** opens a new one from each dashed place and edits every planned one, and the DuoCycle has **Plan another**. `lifeos duo-cycle list` lists them all. ([#205])
- In **Year** and in the annual review, **Set a focus for 2027** opens the place where the focus of that year is written, with the cursor in it. ([#208])
- A Routine can come every month, such as on day 1. In a month without that day it comes on the last one. If you did not open LifeOS on that day, it is in the Backlog when you next do. `lifeos routine create` and `edit` take `--month-day`, and Raycast has it too. ([#236])
- A Routine says how often it was done, such as “Done 9 times in the last 4 weeks”, beside the day it was last done. ([#234])
- A Goal’s card in **Day** names its Project that is due within a week, such as “File the tax return, 2 days left”, also when the Goal itself has months to go. ([#227])
- **Trackers** shows each Tracker week by week over this DuoCycle, so that you can see whether sleep is getting better. Click a Tracker’s name in **Week** to get there. ([#196])
- A Goal can have a number to reach, which the latest value of its Tracker counts toward: “Beta users, 8 of 20”. Its card, its Life Aspiration’s screen, **DuoCycle**, and Raycast show it. In `lifeos`, it is `goal tracker --reach 20`. ([#202])
- A Project lists its Actions, open and done: click “+2, 1 overdue” in the calendar, or **Actions** in the footer. A click on one opens its day. `lifeos project show` lists them too. ([#190])
- The title of **Day** and of **Week** opens **Go to**, where you type a date, such as “18 July”, “last Friday”, or “July 2025”. A date without a year is the last one that there was, and the next one is offered under it. [docs/dates.md](docs/dates.md#in-go-to) says how each is read. ([#232])
- **Move to** and **Move all…** say how full each day already is, such as “14 planned” under **Tomorrow**, and beside a date that you type. The Actions that your Routines will bring on that day are in it. ([#235])
- **End of day** says how many Actions are still open, with **Move all…** to move them to another day from there. **Undo ⌘Z** brings all of them back. ([#189])
- Several Actions can be selected in Day, with ⌘ or ⇧ and a click, or with ⇧↑ and ⇧↓. A bar then moves, completes, or drops all of them, as Return, Space, and Delete do. One ⌘Z brings all of them back. ([#183])
- **New Topic** is at the end of the Topics to choose from, in every form and menu of the app. It makes the Topic and chooses it, and the form keeps what you typed. ([#210])
- Search finds what you wrote: reflections, the notes of weekly reviews, and annual reviews, each with its day, week, or year. This is so in the app, `lifeos search`, and Raycast. `lifeos search --kind action` keeps to one kind, so that an AI agent need not see private texts. ([#237])
- The search field, which ⌘F opens, finds Actions too, by a word of the title or the note. Each says its day, and whether it is done, dropped, or waiting, and a click opens it on its day. ([#181])
- `lifeos search` finds Actions too, of any day, by a word of the title or the note. It says of each whether it is open, waiting, done, or dropped, and on which day. **Search Knowledge** in Raycast lists them, and opens one to complete or reopen it. Install the Raycast extension again to use it with this version. ([#217])
- LifeOS can remind you at the time of an Action with a notification of macOS. It is off until you choose **Remind me at the time of each Action**, in the ⋯ menu of an Action with a time or in the **LifeOS** menu, and macOS asks for permission then. A reminder follows its Action when you move it, and goes when you complete or drop it or mark it as waiting. Only the installed app gives them. ([#185])
- New Action reads a day and a time at the end of the title, such as “Call the bank tomorrow at 3 pm”. The field shows what it read before you press Return, and a click on that keeps the words in the title. Words that belong to it stay, as in “Watch Freaky Friday”. [How LifeOS reads a date or a time](docs/dates.md#in-a-new-action) has the rule. ([#182])
- An Action can have a deadline beside its Do Date. The row says “Due 5 Feb” when that is at most a week away or the Action is planned for after it, and “Was due 5 Feb” once it has passed. It is beside the time in the ⋯ menu, and `lifeos action deadline` sets it. ([#231])
- An Action can wait for someone else. **Mark waiting** in the ⋯ menu takes it out of the Backlog and the day, and puts it under **Waiting**, on the Person it is about and since when. It is never overdue. `lifeos action wait` and `resume` do the same, and `lifeos today` and Raycast list what waits. ([#230])
- An Action can name the Person it is about. Choose them in the ⋯ menu, or with **Add an Action** on their page in **People**, which lists those Actions. When you complete one, **Log interaction** starts the interaction with its title. `lifeos action person` sets it. ([#194])
- An Action can have a note, such as the questions for a call. It is under the title in the ⋯ menu, the row has a small mark, and `lifeos action note` writes it. A long title can now be read in full in the menu. ([#184])
- **Move to** and every other field for a coming date read weekdays, such as “Thursday” and “next Thursday”. The line under the field shows which date that is. [docs/dates.md](docs/dates.md) says how each is read. ([#186])
- You can drop a Project that you let go, instead of putting it on hold for good. Its open Actions are dropped too, the app says how many, and one **Undo ⌘Z** brings all of it back. `lifeos project status <id> dropped` and Raycast can do it as well. ([#229])
- When you drop a Goal, the app says “Dropped”, with **Undo ⌘Z**. That brings the Goal back as it was, also one that was not started. ([#206])
- ⌘Z takes back a Tracker value too, such as a 74 typed for 7.4. It brings back the value from before, also after **Clear** and in **End of day**. ([#191])
- `lifeos` reads weekdays, such as `--do monday` and `--to 'next monday'`, days from now, such as `+2d`, and `--on yesterday`. A time can be `3pm` or `'3:30 pm'`, and `action add` says the time it set. ([#218])

### Changed

- **Add an Action** in the weekly review takes the Action and its day right there, so the review stays open. ([#199])
- A priority of a DuoCycle can name a Goal that is not started. The list marks it, and the DuoCycle says “Not started” for it. ([#203])
- The weekly reviews of the year you began to use LifeOS count from the first week with anything in it: “28 of 40 weekly reviews, since 30 Mar”. Before, the weeks before that looked missed. This is so in **Year**, in the annual review, and in `lifeos annual-review show`. ([#225])
- The button for the next step of a Goal names the Project or the Routine that it starts, such as **Activate Darken the bedroom**. On a Goal’s card, where that does not fit, a message says it. ([#200])
- A Goal’s measure says how many days it is from, such as “Sleep 7.0 h, average of 4 days in the last 4 weeks”. ([#195])
- **Week** comes back to the week that you left, until the next day. **Back to this week** is under the title, and a week of another year says the year. ([#232])
- Every Action in the Backlog has a star that brings it to today, not only the ones that were success Actions of their day. Those are still first, in yellow. An Action of another day that you did today cannot be starred, and its star says why. ([#188])
- **Move all…** of the Backlog moves all or nothing, so a lost connection no longer leaves half of it behind. An Action whose Routine has one on that day already stays, as before. ([#183])
- A fourth star with `lifeos day star` says that three is the most, which three the day has, and that `lifeos day unstar` makes room. Before, it said “success_ids: more than 3”. ([#212])
- `lifeos action move` and `drop` say when the Action loses its star by it: “It is no longer a success Action of 2027-01-28.” With `--json` that is `star_lost_on`. Dropping a Goal or a Project says so too. ([#226])
- `lifeos action add` repeats all that it saved: “Added "Book a room" for 2027-02-01 at 15:00, p2, in Open the beta.” A new Project, Person, or NeuroBit of an Action is named by its title, not by its id. ([#220])
- `lifeos action done` is `lifeos action complete`. A command typed without its first word, such as `lifeos add`, names the one to use: “use lifeos action add”. ([#219])
- In `lifeos`, a day something was done, such as `action complete --on`, no longer takes `tomorrow`. A date that does not exist says so, such as “February has no 31st”. ([#218])
- In Raycast, the time of an Action can be typed as `9:30`, `3pm`, or `3:30 pm` too. ([#218])

### Fixed

- `lifeos today` and `lifeos action list` show the ★ of a success Action that is done, and `--json` has `starred` for it. Before, only `lifeos day show` did. ([#211])
- In **Overview**, a Life Aspiration with no active Goal says “1 to fix”, as its tab does, and the count opens what to fix. Before, the row said “Inactive”. ([#193])
- A Life Aspiration’s screen and **DuoCycle** count what is left to do in the same way, and name what is overdue: “and 2 more, 1 overdue”. Before, **DuoCycle** left out the overdue one, and what is planned after its eight weeks. ([#192])
- **Week** keeps the Actions of a Goal that you completed or dropped, in a row that says “Completed, 7 done”. Before, the row went, and took what you did that week with it. A Goal that is not started has a row too in a week with Actions for it. ([#228])
- When you complete an Action of a coming day, the app says “Done today. It is in today’s list.” Before, it said “Done on today” and did not say where the Action went. ([#180])
- When you drop a Goal, its Projects that are not completed and its open Actions are dropped with it, and leave your day. Before, they stayed, and nothing said so. The app says how many went, and one **Undo ⌘Z** brings all of it back. `lifeos goal status <id> dropped` does the same, and names what went. ([#223])
- A title or time typed in the Action menu is saved when you then move the Action, change something else, or close the menu. Before, only Return saved it, and a typed time was lost. ([#179])
- In **Year**, the name of a Goal is beside its mark. In a past year and late in this one, the check mark was on top of the name or far from it, and “Completed” was cut off. ([#224])
- A date that does not exist says so, such as “February has no 31st.” Before, it got an example of a date, which looked like a hint. Other text in **Move to** gets “Not a date. Try 1 May.” ([#187])

## [1.4.1] - 2026-12-24

### Fixed

- In Raycast, **Goals and Projects** opens again. It stopped with an error as soon as it opened.

## [1.4.0] - 2026-12-24

### Added

- `lifeos`, a command line for LifeOS. It lists your day and your Active Projects, and adds, completes, reopens, moves, and drops Actions. With `--json`, other programs can read its answers. See [README.md](README.md#use-the-command-line). ([#157])
- Installing LifeOS puts `lifeos` in `~/.local/bin`, and gives Claude Code, Codex, Cursor, and Gemini CLI a skill for it. You can ask them "What should I do today?" A file of your own in one of those places stays as it is. See [docs/releasing.md](docs/releasing.md#the-command-line-and-the-skill). ([#157])
- A Raycast extension, with commands to add an Action and to go through your day, and a widget that shows what is open today. See [raycast/README.md](raycast/README.md). ([#157])
- With `lifeos` and its skill, you can list Actions of any day, change an Action's title, priority, time, Project, and NeuroBit, put a Routine on today's list, star a day's success Actions, and write its reflection. A text that changed elsewhere meanwhile is never overwritten: `lifeos` says so with the new code `stale`. ([#161])
- `lifeos` and its skill cover the Alignment Zone. You can list, add, and change Goals, Projects, and Routines, set their status, name a Goal's Tracker, add a Life Aspiration, and edit your Pillars and Purpose. ([#161])
- With `lifeos` and its skill, you can start a DuoCycle, change its priorities, and mark them achieved. You can also do a weekly or an annual review: see what happened, check off the steps, write the texts, and complete it. ([#161])
- `lifeos tracker` covers Trackers: record or clear a day's value, list the values of some days, see averages and yes days, and add, rename, reorder, archive, and restore a Tracker. ([#161])
- With `lifeos` and its skill, you can also work with your Knowledge: create and edit Topics, NeuroBits, People, and interactions, see everything that links to a Topic, move Media along and rate it, and mark what mattered as Notable. Actions and Goals can change their Topics. ([#161])
- The Raycast extension does more. **Today** stars Actions and changes their title, priority, time, Project, NeuroBit, Topics, and day. Three new commands go through your Goals and Projects, run your Routines, and log today's Tracker values. See [raycast/README.md](raycast/README.md). ([#161])
- In Raycast, you can write a day's reflection, mark a DuoCycle priority achieved, do a weekly review, search your Knowledge, add a NeuroBit, and log an interaction. Two more widgets show today's Trackers and the DuoCycle. A text that changed elsewhere while you typed is never overwritten. ([#161])
- `lifeos action list --project <id>` lists the Actions of one Project, and `--days-only` leaves out the open Actions of other days, such as to see next week alone. ([#170])
- `lifeos search <words>` finds what you half remember in your Knowledge. It looks through titles, texts, and interactions, as the search field of the app does, and answers with ids. ([#171])
- `lifeos neurobit create` takes `--stage` and `--rating`, so one command saves a book you already finished. ([#172])
- In Raycast, **Weekly Review** names what has no active Goal or no next Action, **Search Knowledge** also finds words in texts and interactions, **Add NeuroBit** takes a stage and a rating, and a Project shows its open Actions. ([#169], [#170], [#171], [#172])

### Changed

- When you come back to the app, it shows what another program or window changed meanwhile. What you have typed and not saved stays. ([#157])
- `lifeos weekly-review show` names the Life Aspirations with no active Goal and the Projects with no next Action, each with its id. Before, it only counted them. ([#169])

## [1.3.0] - 2026-12-24

### Changed

- When the tabs of your Life Aspirations do not fit, **All 9** at their right lists every one, and the tab of the open one is always in sight. ([#147])
- With no NeuroBits yet, the screen says what they are and has one button to add the first. ([#153])

### Fixed

- Two quick changes to a DuoCycle priority, a Tracker, or a NeuroBit are both saved. Before, the second could be refused as someone else’s. ([#145])
- The reflection is saved also when you move or drop a starred Action of that day at the same moment. Before, it could be refused as someone else’s change. ([#146])
- The Action menu opens over the list, and no longer covers the Goal cards. ([#148])
- A DuoCycle start date that is not a Monday suggests the Monday before it, such as 1 March for 2 March. ([#149])
- A day with hundreds of Actions, and a long list of NeuroBits, open about as fast as short ones. The arrow keys keep the selected Action in sight. ([#150])
- A past year says "2026 is over" instead of "0 days left", and a year with no DuoCycle has no count of priorities. ([#151])
- The side panel of NeuroBits shows an item of the chosen filter, and the arrow keys stay in it. ([#152])
- Buttons do not fade under the pointer when macOS asks for reduced motion. ([#154])
- A late Project shows the title of its next Action, and its date follows. The date no longer covers "Planned" either. ([#155])

## [1.2.0] - 2026-12-24

This release changes the database. Going back to 1.1.0 needs the backup that the install made. See [docs/releasing.md](docs/releasing.md#go-back).

### Added

- You can drop an Action, from its menu or with Delete. It leaves the Backlog and the counts, and nothing is deleted: the day lists it under **Dropped**, with **Restore**. A past day it was due on keeps it as not done. ([#127])
- ⌘Z takes back adding, moving, dropping, completing, starring, and editing an Action. While you type, it takes back the typing first. ([#128])
- You can rename an Action and change its priority, in its menu. ([#99], [#100])
- You can edit a Project's title and target. ([#132])
- **Move all…** beside the Backlog heading moves everything in it to a day you choose. One ⌘Z takes it all back. ([#102])
- **Done on 28 Jan** in the menu of an overdue Action completes it on the day it was for. ([#118])
- You can add or correct the Tracker values and the reflection of a past day, on that day. In Week, clicking a day in a Tracker's row opens it. ([#133])
- A success Action you left open has a star in the Backlog and comes first there. Clicking the star makes it a success Action of today. ([#119])
- A Goal can name the Tracker that measures it, in its form. Its card in Day and its Life Aspiration's screen then show the last four weeks, as in "Sleep 7.0 h on average in the last 4 weeks". Your existing Goals have no Tracker until you edit them. ([#130])
- The Life Aspiration screen says what was last done for the selected Goal, Project, or Routine, and when, as in "Last done Tue 26 Jan, Open a savings account". ([#108])
- You can star the success Actions of a coming day. Moving or dropping one before its day takes its star. ([#101])
- A Goal with nothing planned has a button for its next step, in Week, on its card in Day, on its Life Aspiration's screen, and under **Needs attention**. It adds an Action for a Project of the Goal, or first activates or adds what that needs. In a coming week, the Action is for its Monday. ([#98])
- Year and the annual review show the focus that the review of the year before set. ([#131])
- A video, book, podcast, or course can have a text too, for who recommended it and why. Its form has the field, and the panel shows what you wrote. ([#105])
- An interaction can have Topics of its own, up to 5, for what you talked about. The Topic's page lists it with its first line, and Topics counts it. Interactions you already have get none until you edit them. ([#106])
- A NeuroBit has **Add an Action**, for the Action it is for, such as the page you write from a Note. The Action's row has the NeuroBit's icon, which opens it, and the NeuroBit lists its Actions under **Used in**. The Action's menu can choose a NeuroBit too. Moving, completing, or dropping the Action keeps the link, and ⌘Z takes back adding the Action or changing the link. ([#107])
- Knowledge has a search field, for what you half remember. It looks through titles, texts, and interactions, and ⌘F opens it from any screen. ([#104])
- Everything can be larger: **Zoom In** ⌘+, **Zoom Out** ⌘−, and **Actual Size** ⌘0 in the new View menu, up to twice the size on a large screen. LifeOS remembers it. The window can also be smaller than before. ([#129])

### Changed

- A past day stays as it ended. An Action you move or complete later stays there as not done, with its star, and the day says "Moved to 29 Jan" or "Done 29 Jan". Before, moving one made the day look better than it was. Moves made before this release are not brought back. ([#86])
- The checkbox on a past day says whether the Action was done that day, not today. ([#118])
- Today's Actions come before the Backlog. ([#115])
- A Goal card counts apart what is for today and what is overdue, as in "1 today, 3 overdue". ([#116])
- Week leaves out counts of nothing, and shows several overdue Actions of a Goal as one box, "3 overdue". ([#117])
- A Goal card with nothing today says when something was last done, also before this week, as in "Nothing done since 12 Sep". ([#108])
- "Days to target" counts from the day that is open, and says "3 days late" after the target. ([#91])
- The Project lists in New Action and in the Action menu show the Projects under their Goals. ([#123])
- Topics lists Goals in the same order as Week, DuoCycle, and Year: by Life Aspiration, then by target. ([#124])
- The Pillars in the Overview are plain text, and no longer look like buttons. ([#125])
- The counts of things to fix open a list of what they count, each with a button that fixes it: in the Alignment Zone and in the weekly review. ([#88], [#89])
- A Goal with nothing planned has a dashed amber outline on its Life Aspiration's screen. ([#88])
- **Notes** in Week is now **Open review**, and says how many reflections the week has. ([#95])
- **Week** opens the week of the day that is open, such as next week while you plan its Monday. ([#98])
- The reflection, the weekly notes, and the annual review say "Not saved yet" while you type and "Saved" once they are. Return leaves the reflection field, and **Save reflection** closes the End of day panel. ([#92])
- Escape asks before it closes a form with something typed. ([#126])
- Quitting saves what you typed. If something cannot be saved, such as an open form, it asks first. ([#81])
- Return opens the menu of the selected Action, with the cursor in **Move to**, so you can move an Action without the mouse. When it leaves the list, the next one is selected. ([#103])
- Tab leaves a text area instead of typing a tab. Option-Tab types one. ([#84])
- New Action is as wide as the header has room for, so you see more of what you type. ([#90])
- A Tracker number that is at least five times your usual one is saved, and the app says beside it what is usual, as in "Usually about 6.8 h". ([#113])
- A form says when the target you type for a Goal or a Project is in the past. You can still use it. ([#114])
- The field for an interaction, also when you edit one, grows with its text, so you see all of it. Return still saves, and Option-Return starts a new line. ([#96])
- The days of the week on a Goal's card have their letters, and each shows how many Actions were done, a ring for planned ones, or an empty square. Before, they were faint shades that nothing explained. ([#120])
- A button that you cannot press yet has plain gray text that can be read, instead of a pale copy of its colors. ([#121])
- Placeholders, and in the light theme the stars, have more contrast. ([#129])

### Fixed

- The Action menu stays open after you set a time, so you can set the date too. ([#93])
- A reflection or a Tracker number is no longer lost when you go to another screen or quit before pressing Return. If the server is away, it is saved once the server is back. ([#81])
- Review text is no longer lost when you go to another week or year while writing. ([#109])
- In the light theme, the circles of a scale such as Energy are filled up to the value you chose. They looked empty there. The End of day panel also says it in words, such as "4 of 5". ([#110])
- A half-typed interaction, Topic, Person, Tracker, or Life Aspiration is still there when you come back to its screen. ([#81])
- ⌘N and **Add one** put the cursor in New Action from every screen. ([#83])
- Forms open with the cursor in their first field. ([#111])
- Tab goes from New Action to the Action list and on to the footer, and stays inside an open menu or form. ([#84])
- An error goes away once you correct the text it is about, in New Action, in forms, and in every other field. It also goes when you cancel the form. ([#112])
- **Add today** no longer covers one of a Routine's coming days. ([#85])
- A Routine of a Goal that is not active is drawn quiet and says "Starts with the Goal", in place of **Add today**. ([#122])
- Day shows your Goals as soon as one is active, also before the first Action. ([#87])
- The weekly review stays on this week when you open next week to plan it, and says which week it is of. ([#94])
- Adding an interaction, or changing what the panel shows in NeuroBits, no longer jumps to another Person or NeuroBit. The next interaction is saved on the Person you see. ([#82])
- The form for a new Note or Document no longer suggests "A book, a course, a podcast…" as its title. Each kind has a hint of its own. ([#97])

## [1.1.0] - 2026-12-23

This release changes the database. Going back to 1.0.0 needs the backup that the install made. See [docs/releasing.md](docs/releasing.md#go-back).

### Added

- A Routine can have days of the week. It comes on the list by itself on those days, and coming days show it ahead of time. Existing Routines have no days until you edit them. ([#48])
- An Action can have a time, such as 15:30. You set it in the Action's menu, and the Day shows it. There are no reminders. ([#60])
- You can edit a Goal's title, target, Topics, and Life Aspiration. ([#53])
- You can edit the next DuoCycle before it starts. ([#52])
- **Move to** has a **Today** button for an Action from another day. ([#49])
- A Life Aspiration with a Goal that has not started offers to activate it. ([#58])

### Changed

- Forms and **Move to** read dates such as "1 May" and "tomorrow". Forms say what they still need. The dates of interactions still need YYYY-MM-DD. ([#61])
- A past day keeps its starred Actions under **A success if**. ([#51])
- Once a Routine with days has come round again, its missed Action leaves the Backlog. ([#48])
- Before the first DuoCycle, the strip at the top explains what one is. ([#62])
- An empty Overview says where to add a Goal. ([#59])

### Fixed

- A Tracker error goes away as soon as the number is right, and a typed number is no longer erased by pressing another control. ([#46])
- The message about a fourth star no longer covers the next Action. ([#47])
- **Move to** shows an error for a date it cannot read. ([#50])
- The DuoCycle and the Alignment Zone agree on what a Routine has planned. ([#54])
- A Goal's line in the DuoCycle starts on the day the Goal was created, not weeks earlier. ([#55])
- The Year counts the priorities of a DuoCycle only once it has begun. ([#56])
- The Week shows its Actions when there is no Goal. ([#57])

## [1.0.0] - 2026-12-22

The first release: a native Mac app and its server, which starts at login and has an icon in the menu bar.

- **Focus Zone:** each day's Actions and Backlog, up to three success Actions, and the End of day with Trackers and a reflection.
- **Alignment Zone:** Pillars and Purpose, and Life Aspirations with their Goals, Projects, and Routines.
- **Cycles:** the Week, DuoCycle, and Year, with weekly and annual reviews.
- **Knowledge:** Topics, NeuroBits, People, and Notables to remember.

[Unreleased]: https://github.com/JayminPatel007/lifeos/compare/v1.7.0...main
[1.7.0]: https://github.com/JayminPatel007/lifeos/compare/v1.6.0...v1.7.0
[1.6.0]: https://github.com/JayminPatel007/lifeos/compare/v1.5.0...v1.6.0
[1.5.0]: https://github.com/JayminPatel007/lifeos/compare/v1.4.1...v1.5.0
[1.4.1]: https://github.com/JayminPatel007/lifeos/compare/v1.4.0...v1.4.1
[1.4.0]: https://github.com/JayminPatel007/lifeos/compare/v1.3.0...v1.4.0
[1.3.0]: https://github.com/JayminPatel007/lifeos/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/JayminPatel007/lifeos/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/JayminPatel007/lifeos/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/JayminPatel007/lifeos/releases/tag/v1.0.0
[#46]: https://github.com/JayminPatel007/lifeos/issues/46
[#47]: https://github.com/JayminPatel007/lifeos/issues/47
[#48]: https://github.com/JayminPatel007/lifeos/issues/48
[#49]: https://github.com/JayminPatel007/lifeos/issues/49
[#50]: https://github.com/JayminPatel007/lifeos/issues/50
[#51]: https://github.com/JayminPatel007/lifeos/issues/51
[#52]: https://github.com/JayminPatel007/lifeos/issues/52
[#53]: https://github.com/JayminPatel007/lifeos/issues/53
[#54]: https://github.com/JayminPatel007/lifeos/issues/54
[#55]: https://github.com/JayminPatel007/lifeos/issues/55
[#56]: https://github.com/JayminPatel007/lifeos/issues/56
[#57]: https://github.com/JayminPatel007/lifeos/issues/57
[#58]: https://github.com/JayminPatel007/lifeos/issues/58
[#59]: https://github.com/JayminPatel007/lifeos/issues/59
[#60]: https://github.com/JayminPatel007/lifeos/issues/60
[#61]: https://github.com/JayminPatel007/lifeos/issues/61
[#62]: https://github.com/JayminPatel007/lifeos/issues/62
[#81]: https://github.com/JayminPatel007/lifeos/issues/81
[#82]: https://github.com/JayminPatel007/lifeos/issues/82
[#83]: https://github.com/JayminPatel007/lifeos/issues/83
[#84]: https://github.com/JayminPatel007/lifeos/issues/84
[#85]: https://github.com/JayminPatel007/lifeos/issues/85
[#86]: https://github.com/JayminPatel007/lifeos/issues/86
[#87]: https://github.com/JayminPatel007/lifeos/issues/87
[#88]: https://github.com/JayminPatel007/lifeos/issues/88
[#89]: https://github.com/JayminPatel007/lifeos/issues/89
[#90]: https://github.com/JayminPatel007/lifeos/issues/90
[#91]: https://github.com/JayminPatel007/lifeos/issues/91
[#92]: https://github.com/JayminPatel007/lifeos/issues/92
[#93]: https://github.com/JayminPatel007/lifeos/issues/93
[#94]: https://github.com/JayminPatel007/lifeos/issues/94
[#95]: https://github.com/JayminPatel007/lifeos/issues/95
[#96]: https://github.com/JayminPatel007/lifeos/issues/96
[#97]: https://github.com/JayminPatel007/lifeos/issues/97
[#98]: https://github.com/JayminPatel007/lifeos/issues/98
[#99]: https://github.com/JayminPatel007/lifeos/issues/99
[#100]: https://github.com/JayminPatel007/lifeos/issues/100
[#101]: https://github.com/JayminPatel007/lifeos/issues/101
[#102]: https://github.com/JayminPatel007/lifeos/issues/102
[#103]: https://github.com/JayminPatel007/lifeos/issues/103
[#104]: https://github.com/JayminPatel007/lifeos/issues/104
[#105]: https://github.com/JayminPatel007/lifeos/issues/105
[#106]: https://github.com/JayminPatel007/lifeos/issues/106
[#107]: https://github.com/JayminPatel007/lifeos/issues/107
[#108]: https://github.com/JayminPatel007/lifeos/issues/108
[#109]: https://github.com/JayminPatel007/lifeos/issues/109
[#110]: https://github.com/JayminPatel007/lifeos/issues/110
[#111]: https://github.com/JayminPatel007/lifeos/issues/111
[#112]: https://github.com/JayminPatel007/lifeos/issues/112
[#113]: https://github.com/JayminPatel007/lifeos/issues/113
[#114]: https://github.com/JayminPatel007/lifeos/issues/114
[#115]: https://github.com/JayminPatel007/lifeos/issues/115
[#116]: https://github.com/JayminPatel007/lifeos/issues/116
[#117]: https://github.com/JayminPatel007/lifeos/issues/117
[#118]: https://github.com/JayminPatel007/lifeos/issues/118
[#119]: https://github.com/JayminPatel007/lifeos/issues/119
[#120]: https://github.com/JayminPatel007/lifeos/issues/120
[#121]: https://github.com/JayminPatel007/lifeos/issues/121
[#122]: https://github.com/JayminPatel007/lifeos/issues/122
[#123]: https://github.com/JayminPatel007/lifeos/issues/123
[#124]: https://github.com/JayminPatel007/lifeos/issues/124
[#125]: https://github.com/JayminPatel007/lifeos/issues/125
[#126]: https://github.com/JayminPatel007/lifeos/issues/126
[#127]: https://github.com/JayminPatel007/lifeos/issues/127
[#128]: https://github.com/JayminPatel007/lifeos/issues/128
[#129]: https://github.com/JayminPatel007/lifeos/issues/129
[#130]: https://github.com/JayminPatel007/lifeos/issues/130
[#131]: https://github.com/JayminPatel007/lifeos/issues/131
[#132]: https://github.com/JayminPatel007/lifeos/issues/132
[#133]: https://github.com/JayminPatel007/lifeos/issues/133
[#145]: https://github.com/JayminPatel007/lifeos/issues/145
[#146]: https://github.com/JayminPatel007/lifeos/issues/146
[#147]: https://github.com/JayminPatel007/lifeos/issues/147
[#148]: https://github.com/JayminPatel007/lifeos/issues/148
[#149]: https://github.com/JayminPatel007/lifeos/issues/149
[#150]: https://github.com/JayminPatel007/lifeos/issues/150
[#151]: https://github.com/JayminPatel007/lifeos/issues/151
[#152]: https://github.com/JayminPatel007/lifeos/issues/152
[#153]: https://github.com/JayminPatel007/lifeos/issues/153
[#154]: https://github.com/JayminPatel007/lifeos/issues/154
[#155]: https://github.com/JayminPatel007/lifeos/issues/155
[#157]: https://github.com/JayminPatel007/lifeos/issues/157
[#161]: https://github.com/JayminPatel007/lifeos/issues/161
[#169]: https://github.com/JayminPatel007/lifeos/issues/169
[#170]: https://github.com/JayminPatel007/lifeos/issues/170
[#171]: https://github.com/JayminPatel007/lifeos/issues/171
[#172]: https://github.com/JayminPatel007/lifeos/issues/172
[#179]: https://github.com/JayminPatel007/lifeos/issues/179
[#180]: https://github.com/JayminPatel007/lifeos/issues/180
[#181]: https://github.com/JayminPatel007/lifeos/issues/181
[#182]: https://github.com/JayminPatel007/lifeos/issues/182
[#183]: https://github.com/JayminPatel007/lifeos/issues/183
[#184]: https://github.com/JayminPatel007/lifeos/issues/184
[#185]: https://github.com/JayminPatel007/lifeos/issues/185
[#186]: https://github.com/JayminPatel007/lifeos/issues/186
[#187]: https://github.com/JayminPatel007/lifeos/issues/187
[#188]: https://github.com/JayminPatel007/lifeos/issues/188
[#189]: https://github.com/JayminPatel007/lifeos/issues/189
[#190]: https://github.com/JayminPatel007/lifeos/issues/190
[#191]: https://github.com/JayminPatel007/lifeos/issues/191
[#192]: https://github.com/JayminPatel007/lifeos/issues/192
[#193]: https://github.com/JayminPatel007/lifeos/issues/193
[#194]: https://github.com/JayminPatel007/lifeos/issues/194
[#195]: https://github.com/JayminPatel007/lifeos/issues/195
[#196]: https://github.com/JayminPatel007/lifeos/issues/196
[#197]: https://github.com/JayminPatel007/lifeos/issues/197
[#198]: https://github.com/JayminPatel007/lifeos/issues/198
[#199]: https://github.com/JayminPatel007/lifeos/issues/199
[#200]: https://github.com/JayminPatel007/lifeos/issues/200
[#201]: https://github.com/JayminPatel007/lifeos/issues/201
[#202]: https://github.com/JayminPatel007/lifeos/issues/202
[#203]: https://github.com/JayminPatel007/lifeos/issues/203
[#204]: https://github.com/JayminPatel007/lifeos/issues/204
[#205]: https://github.com/JayminPatel007/lifeos/issues/205
[#206]: https://github.com/JayminPatel007/lifeos/issues/206
[#207]: https://github.com/JayminPatel007/lifeos/issues/207
[#208]: https://github.com/JayminPatel007/lifeos/issues/208
[#209]: https://github.com/JayminPatel007/lifeos/issues/209
[#210]: https://github.com/JayminPatel007/lifeos/issues/210
[#211]: https://github.com/JayminPatel007/lifeos/issues/211
[#212]: https://github.com/JayminPatel007/lifeos/issues/212
[#213]: https://github.com/JayminPatel007/lifeos/issues/213
[#214]: https://github.com/JayminPatel007/lifeos/issues/214
[#215]: https://github.com/JayminPatel007/lifeos/issues/215
[#216]: https://github.com/JayminPatel007/lifeos/issues/216
[#217]: https://github.com/JayminPatel007/lifeos/issues/217
[#218]: https://github.com/JayminPatel007/lifeos/issues/218
[#219]: https://github.com/JayminPatel007/lifeos/issues/219
[#220]: https://github.com/JayminPatel007/lifeos/issues/220
[#221]: https://github.com/JayminPatel007/lifeos/issues/221
[#223]: https://github.com/JayminPatel007/lifeos/issues/223
[#224]: https://github.com/JayminPatel007/lifeos/issues/224
[#225]: https://github.com/JayminPatel007/lifeos/issues/225
[#226]: https://github.com/JayminPatel007/lifeos/issues/226
[#227]: https://github.com/JayminPatel007/lifeos/issues/227
[#228]: https://github.com/JayminPatel007/lifeos/issues/228
[#229]: https://github.com/JayminPatel007/lifeos/issues/229
[#230]: https://github.com/JayminPatel007/lifeos/issues/230
[#231]: https://github.com/JayminPatel007/lifeos/issues/231
[#232]: https://github.com/JayminPatel007/lifeos/issues/232
[#233]: https://github.com/JayminPatel007/lifeos/issues/233
[#234]: https://github.com/JayminPatel007/lifeos/issues/234
[#235]: https://github.com/JayminPatel007/lifeos/issues/235
[#236]: https://github.com/JayminPatel007/lifeos/issues/236
[#237]: https://github.com/JayminPatel007/lifeos/issues/237
[#248]: https://github.com/JayminPatel007/lifeos/issues/248
[#249]: https://github.com/JayminPatel007/lifeos/issues/249
[#250]: https://github.com/JayminPatel007/lifeos/issues/250
[#251]: https://github.com/JayminPatel007/lifeos/issues/251
[#252]: https://github.com/JayminPatel007/lifeos/issues/252
[#253]: https://github.com/JayminPatel007/lifeos/issues/253
[#254]: https://github.com/JayminPatel007/lifeos/issues/254
[#255]: https://github.com/JayminPatel007/lifeos/issues/255
[#256]: https://github.com/JayminPatel007/lifeos/issues/256
[#257]: https://github.com/JayminPatel007/lifeos/issues/257
[#258]: https://github.com/JayminPatel007/lifeos/issues/258
[#259]: https://github.com/JayminPatel007/lifeos/issues/259
[#260]: https://github.com/JayminPatel007/lifeos/issues/260
[#261]: https://github.com/JayminPatel007/lifeos/issues/261
[#262]: https://github.com/JayminPatel007/lifeos/issues/262
[#263]: https://github.com/JayminPatel007/lifeos/issues/263
[#268]: https://github.com/JayminPatel007/lifeos/issues/268
[#269]: https://github.com/JayminPatel007/lifeos/issues/269
[#270]: https://github.com/JayminPatel007/lifeos/issues/270
[#281]: https://github.com/JayminPatel007/lifeos/issues/281
[#282]: https://github.com/JayminPatel007/lifeos/issues/282
[#283]: https://github.com/JayminPatel007/lifeos/issues/283
[#284]: https://github.com/JayminPatel007/lifeos/issues/284
[#285]: https://github.com/JayminPatel007/lifeos/issues/285
[#286]: https://github.com/JayminPatel007/lifeos/issues/286
[#287]: https://github.com/JayminPatel007/lifeos/issues/287
[#288]: https://github.com/JayminPatel007/lifeos/issues/288
[#289]: https://github.com/JayminPatel007/lifeos/issues/289
[#290]: https://github.com/JayminPatel007/lifeos/issues/290
[#291]: https://github.com/JayminPatel007/lifeos/issues/291
[#292]: https://github.com/JayminPatel007/lifeos/issues/292
