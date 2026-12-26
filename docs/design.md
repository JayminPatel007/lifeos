# LifeOS design

This is the visual design for the whole app. It covers colors, type, spacing, every shared component with its states, the layout of every screen, and what was decided against. You should be able to build from it without asking anything. Terms such as Action, DuoCycle, and NeuroBit are defined in [`GLOSSARY.md`](../GLOSSARY.md).

The layout is called **Lifelines** and the visual style is called **Signal**. The screenshots in [`docs/design/`](design/) come from an HTML prototype at 1200 × 780 points. Sizes in this document are egui points. Where a screenshot and this document disagree, this document wins.

**What was reviewed.** The owner approved the Day, Week, DuoCycle, Year, Life Aspiration, and Knowledge screens. The remaining screens, forms, and states were drawn afterwards to complete the set. [Section 13](#13-settled-while-writing) lists them, with every rule that was settled without a review.

Contents:

1. [Principles](#1-principles)
2. [Color](#2-color)
3. [Type](#3-type)
4. [Spacing, shape, and motion](#4-spacing-shape-and-motion)
5. [Icons](#5-icons)
6. [The window](#6-the-window)
7. [Lines: the shared drawing rules](#7-lines-the-shared-drawing-rules)
8. [Components and their states](#8-components-and-their-states)
9. [Screens](#9-screens)
10. [Behavior on every screen](#10-behavior-on-every-screen)
11. [Data the design needs](#11-data-the-design-needs)
12. [Decided against](#12-decided-against)
13. [Settled while writing](#13-settled-while-writing)
14. [Building it in egui](#14-building-it-in-egui)

## 1. Principles

1. **Each view answers one question.** Leave out anything that does not help answer it.
   | View | Question |
   |---|---|
   | Day | What do I do now, and what is it for? |
   | Week | Is every Goal moving? |
   | DuoCycle | Will the priorities land in the time left? |
   | Year | Where does each Life Aspiration land? |
   | Life Aspiration | What feeds each Goal, and what is missing? |
   | Topics | Is what I know helping a Goal? |
2. **A line means "this serves that".** Lines join Actions to Goals, Goals to time, and Topics to Goals. Never use a line as decoration.
3. **Time left is always in view.** Day, Week, DuoCycle, and Life Aspiration open with the days left in the DuoCycle. Year shows the days left in the year.
4. **What is left out is as visible as what is done.** A Goal with nothing planned gets a dashed line and amber text, and a button that fixes it where there is one.
5. **Hue belongs to Life Aspirations.** The rest of the interface is neutral. The only other colors are the status colors in section 2.

## 2. Color

The app opens in the dark theme. Both themes use the same token names, so no screen names a hex value.

### Neutrals and status

| Token | Dark | Light | Use |
|---|---|---|---|
| `bg` | `#121317` | `#f7f7fa` | Window |
| `panel` | `#1b1d23` | `#ffffff` | Footers, side panels, dialogs, menus, cards, row hover, today's column |
| `raised` | `#262931` | `#e9eaf0` | Buttons, fields, selected row, selected section tab |
| `raised_hover` | `#343842` | `#dadce6` | Hover on anything that rests on `raised` |
| `line` | `#282b34` | `#dfe1e9` | Dividers, row rules, grid lines |
| `text` | `#f0f1f5` | `#15172a` | Titles and content |
| `text_2` | `#b7bac5` | `#4a4e61` | Supporting text, idle tabs, days still ahead in the time strip |
| `text_3` | `#9296a3` | `#5d6175` | Counts, hints, done Actions, checkbox outlines |
| `accent` | `#f0f1f5` | `#1b1d30` | Primary button, chosen segment, today's header, focus ring |
| `accent_hover` | `#ffffff` | `#34375a` | Hover on the primary button |
| `on_accent` | `#15161b` | `#ffffff` | Text on `accent` |
| `gone` | `#30333d` | `#d9dbe4` | Days that have passed in the time strip |
| `attention` | `#f3b14f` | `#8f4b00` | Overdue, nothing planned, no active Goal, no next Action. Also the Scheduled priority |
| `error` | `#ff8379` | `#c0332a` | Failed saves and invalid input. Also the Urgent priority |
| `done` | `#70cfa0` | `#13734f` | Checked boxes and completed reviews |
| `star` | `#f5c451` | `#8f6300` | Success stars and ratings |
| `notable` | `#ee86ac` | `#b83a6c` | The Notable mark |
| `scrim` | `#07080b` at 72% | `#15172a` at 45% | Behind dialogs |
| `highlight` | `#655633` | `#ffea9d` | Behind highlighted text in the Guiding Principles |
| `offline` | `#41292b` | `#ecd0d0` | The "Server unreachable" bar |

Contrast against `bg`, `panel`, and `raised`, worst case of the three:

| Text token | Dark | Light |
|---|---|---|
| `text` | 12.9 | 14.7 |
| `text_2` | 7.5 | 6.9 |
| `text_3` | 4.9 | 5.1 |
| `attention` | 7.8 | 5.5 |
| `error` | 6.1 | 4.7 |
| `done` | 7.7 | 4.9 |

All pass the 4.5 minimum. On a Goal card, `text`, `text_2`, and `attention` pass it too, on every hue. `text_3` does not in dark, so a card has no text in it.

`star` and `notable` are for icons only, never for text. A mark that carries a meaning has at least 3: the icons, the hues, and the outlines in `text_3`. The tests in `mac/Tests/LifeOSUITests` check all of these. `line`, `edge`, and `gone` have less, so nothing depends on seeing them. The time strip also says in words how many days are left, and its passed and coming days differ from each other by 5.9.

### Life Aspiration hues

A Life Aspiration has no color field. Give hues in the order the aspirations were created, and start again after the eighth. An aspiration keeps its hue on every screen. Anything without a Goal uses `none`.

| Order | Name | Dark | Light |
|---|---|---|---|
| 1 | `coral` | `#ff8268` | `#c4402a` |
| 2 | `indigo` | `#8c9dff` | `#4257d6` |
| 3 | `violet` | `#cf97ea` | `#9a4fb8` |
| 4 | `green` | `#4fcb9a` | `#127a52` |
| 5 | `cyan` | `#4fc3dc` | `#0e7490` |
| 6 | `lime` | `#a8c653` | `#5b7010` |
| 7 | `rose` | `#f288b9` | `#b0356f` |
| 8 | `tan` | `#c9a58a` | `#7d5a43` |
| – | `none` | `#777c8c` | `#80849a` |

Three tints come from each hue. Mix the hue into `panel` in plain sRGB and paint the solid result, not a transparent color.

| Tint | Hue in the mix, dark | Hue in the mix, light | Use |
|---|---|---|---|
| `card` | 20% | 13% | Goal card and tree node fill |
| `chip` | 34% | 34% | Week chip fill |
| `edge` | 55% | 55% | Goal card outline |

The results for the first four hues, to test the mixing code against:

| Hue | `card` dark | `chip` dark | `edge` dark | `card` light | `chip` light | `edge` light |
|---|---|---|---|---|---|---|
| `coral` | `#493131` | `#693f3a` | `#985549` | `#f7e6e3` | `#ebbeb7` | `#df968a` |
| `indigo` | `#32374f` | `#41496e` | `#59639c` | `#e6e9fa` | `#bfc6f1` | `#97a3e8` |
| `violet` | `#3f354b` | `#584667` | `#7e6090` | `#f2e8f6` | `#ddc3e7` | `#c79ed8` |
| `green` | `#25403b` | `#2d584b` | `#387d64` | `#e0eee9` | `#aed2c4` | `#7db6a0` |

Text on a full hue uses `on_hue`, which is `#15161b` in dark and `#ffffff` in light. Text on a tint uses `text` and `text_2`.

Color is never the only signal. Overdue also shows a date, "nothing planned" also has a dashed line and words, and every Goal card names its Life Aspiration.

## 3. Type

One family, **Archivo**, as a variable font ([Google Fonts](https://github.com/google/fonts/tree/main/ofl/archivo), SIL Open Font License). Bundle `Archivo[wdth,wght].ttf` and set the weight per text style. Leave the width at 100.

| Style | Size / line | Weight | Spacing | Use |
|---|---|---|---|---|
| `figure` | 46 / 46 | 700 | −1.5 | Days left |
| `figure_2` | 26 / 30 | 700 | −0.5 | Totals in Year and Annual review |
| `figure_3` | 20 / 24 | 700 | 0 | Days to target on a Goal card |
| `purpose` | 26 / 34 | 600 | −0.3 | Purpose |
| `page` | 24 / 30 | 650 | 0 | The name on a Topic page |
| `title` | 20 / 26 | 650 | 0 | Day title, dialog title, page header |
| `panel_title` | 22 / 27 | 650 | 0 | Side panel title, empty-state title |
| `subtitle` | 18 / 24 | 650 | 0 | Week and Year range, day numbers |
| `note` | 18 / 25 | 550 | 0 | A Remembrance note |
| `card_title` | 14.5 / 18 | 650 | 0 | Goal card, person, Tracker |
| `heading` | 14 / 18 | 650 | 0 | Section headings |
| `nav` | 14 / 18 | 500, current 650 | 0 | Zone tabs |
| `read` | 14.5 / 21 | 400 | 0 | NeuroBit body, person note |
| `body` | 13.5 / 18 | 400, titles 500 | 0 | Default |
| `label` | 12.5 / 16 | 400, buttons and priorities 600 | 0 | Buttons, chips, secondary lines |
| `small` | 12 / 16 | 400 | 0 | Axis labels, the aspiration name on a card |

- The smallest text is 12, except the month initials under the Tracker bars, which are 10.
- Use sentence case everywhere. No all caps, and no italics except where the Markdown of the Guiding Principles asks for them.
- A count follows its heading after an 8 point gap, in weight 400 and `text_3`: "Backlog 2".
- Cut a long title with "…" and show the full title on hover. Never shrink text to fit.
- Write dates as "28 Jan" in lists and "Thursday, 28 January" in titles. Add the year only when it is not the current one. Date fields take "1 May 2027", "May 1", "tomorrow", "next Thursday", "in 3 weeks", or `2027-05-01`, and show the date in words under the field as it is typed. [dates.md](dates.md) says how each is read. A day that its month does not have gets an error, "February has no 31st." The dates of interactions take `YYYY-MM-DD`.

## 4. Spacing, shape, and motion

**Spacing.** Use 2, 4, 6, 8, 12, 14, 18, 24, and 40. The window margin is 24 on both sides. Gaps between related controls are 6 or 8. Groups are 18 or more apart.

**Corners.**

| Radius | Use |
|---|---|
| 2 to 4 | Strip cells, checkboxes, day squares, small segments |
| 5 to 6 | Chips, buttons, tags, rows |
| 8 | Fields, section tabs, the view switch |
| 9 to 10 | Tree nodes, Goal cards |
| 12 | Menus and the End of day panel |
| 14 | Dialogs |

**Outlines.** 1 for dividers, 1.5 for cards, chips, and checkboxes, 2 for focus and selection.

**Shadows.** Only the weekly review drawer has one: 24 to the left, blurred 48, black at 40%. Dialogs use the scrim. Menus use a 1 point `text_3` outline.

**Motion.** Hover fades take 80 ms. The drawer slides in over 160 ms and dialogs fade in over 120 ms, both easing out. Nothing else moves, and nothing animates while idle. If the system asks for reduced motion, use none.

## 5. Icons

[Phosphor](https://github.com/phosphor-icons/core) (MIT), as an icon font. Regular weight, and Fill for the "on" star and the Notable mark. Icons sit beside a word, except for the ones marked below, which need a screen reader name.

| Use | Icon | Code |
|---|---|---|
| Back, previous, next | caret-left, caret-right | `e138`, `e13a` |
| Select, open upward, reorder | caret-down, caret-up | `e136`, `e13c` |
| Add | plus | `e3d4` |
| Checked | check | `e182` |
| Success star, rating (icon only) | star | `e46a` |
| Notable | sparkle | `e6a2` |
| Row menu (icon only) | dots-three | `e1fe` |
| Close, clear (icon only) | x | `e4f6` |
| Project, Routine | folder, repeat | `e25a`, `e3f6` |
| Goal, Action | target, check-circle | `e47c`, `e184` |
| Media, Note, Document | play-circle, pencil-simple, file-text | `e3d2`, `e3b4`, `e23a` |
| NeuroBits as a count | books | `e758` |
| Person | user | `e4c2` |
| Note of an Action | text-align-left | `e484` |
| Link | link | `e2e2` |
| Error, offline | warning | `e4e0` |
| Changed elsewhere | info | `e2ce` |
| Guiding Principles (icon only) | compass | `e1c8` |
| Archived | archive | `e00c` |

Icons are 16 in rows and 12 to 13 in chips and buttons.

## 6. The window

The window opens at 1200 × 780, and its minimum is 960 × 600.

**Zoom.** Zoom In ⌘+, Zoom Out ⌘−, and Actual Size ⌘0 in the View menu change the size of everything at once, in steps of 10% from 100% to 200%. The choice is remembered. Every size in this document is at 100%. The minimum window grows with it, so 150% needs 1440 × 900. The largest size is the one whose minimum window still fits the screen, such as 170% on 1728 × 1117. Zoom In is off from there. The window grows only when its content would no longer fit.

| Band | Height | Contents |
|---|---|---|
| Navigation | 48 | "LifeOS", the four zones, and the view switch at the right |
| Offline bar | 38 | Only while the server is unreachable. In screens with a time strip it goes under the strip |
| Time strip | 70 | Day, Week, DuoCycle, Year, Life Aspiration |
| Header | 46 to 58 | Date, tabs, or page title |
| Content | the rest | Scrolls vertically. Never scrolls sideways |
| Footer | 58 to 184 | Differs per screen. Fixed, on `panel`, with a `line` on top |

**Wider windows.** The content width is the window width less 48, and has no maximum. Let `W` be that width, 1152 as the window opens.

| Fixed | Takes the extra width |
|---|---|
| The left gutter of 230 in Week, DuoCycle, and Year | The calendar to its right |
| The Goal cards of 362 and the 140 gap for curves | The Action or Topic list |
| Tree columns up to x = 438 in Life Aspiration | The calendar to its right |
| Side panels of 366 | The main column |

**Taller windows.** Only the scrolling content grows.

**Narrower and lower windows.** Down to 960 × 600 nothing is cut off or out of reach.

| Where | What gives way |
|---|---|
| Day | The 140 gap for curves goes down to 60 before the list gets narrower |
| Week, this week | Today goes down from 220, so that no coming day is under 84 |
| Week footer | The steps are one word each, such as "Projects", with the whole title on hover |
| Life Aspiration | The weeks go down from 78, and only every second or third month has its name. A Goal's date is left of its tick when the edge is too close |
| Knowledge | The search field and the field for something new share what the tabs leave |
| Trackers | What a Tracker takes, such as "h, 1 decimal place", is on two lines |
| Year footer | "Highlights, Lessons, Next year’s focus" goes, and the totals move closer |
| Menus, dialogs, the End of day panel, and the weekly review drawer | What does not fit scrolls. Titles, buttons, and the weekly notes stay in view |

**Navigation.** Zones are plain text, 24 apart. The current one is `text` at weight 650, and the others are `text_2`. The view switch holds Day, Week, DuoCycle, and Year.

- **Focus Zone** and **Day** are the same screen.
- **Cycles** opens the last used of Week, DuoCycle, and Year, starting with Week.
- **Alignment Zone** opens the last used tab, starting with Overview.
- In the Alignment Zone and Knowledge, no view is selected in the switch.

**Time strip.** The left 230 points show the `figure` and two lines of `text_2`: "days left / in this DuoCycle". To the right are 8 weeks of 7 cells.

- A cell is 20 high with a radius of 2, and cells are 2 apart. Leave 6 after each week.
- Past days are `gone`, coming days are `text_2`, and today is `text` with a 2 point ring set 2 away.
- Under each week is the date of its Monday. The current week says "This week" in `text`, weight 650.
- On Day, when another day is open, that day also gets a 2 point outline.
- Clicking a cell opens that day in Day.
- The number counts the days after today. On the last day it reads "0 days left".
- Year has 12 months instead of weeks. Each is as wide as its number of days, with the passed part in `gone`.

Other cases of the time strip:

| Case | Figure and words | Cells |
|---|---|---|
| No DuoCycle | None | No cells. One line: "A DuoCycle is eight weeks toward one to three priorities. Start one, and the days left show here.", with **New DuoCycle** at the right. The DuoCycle screen has no strip then, because it says the same |
| DuoCycle saved, not begun | Days until it starts, and "days until / your DuoCycle starts" | All cells `text_2`, no today mark |
| Past year | "2026" and "is over" | All months `gone` |
| Coming year | Days until 1 January, and "days until / 2028 starts" | All months `text_2` |

**Zen mode.** **Turn zen mode on** in the command palette, or **Zen Mode** in the View menu, leaves only the work.

| Screen | What goes away |
|---|---|
| Every screen | The navigation bar and the time strip |
| Day, as well | The Goal cards, the curves, and the footer. The list is in the middle, 650 wide |

- Day keeps its header and every section of its list. With nothing planned, it has the centered empty state of section 8.
- The messages, **Undo**, and the bar for several Actions stay. Day has 52 more at the end of its list, so that the last rows scroll clear of them.
- The reflection and a typed Tracker number are saved as the footer goes. **Open End of day** in the palette still opens the panel.
- Zen mode stays on from screen to screen. Escape leaves it, once nothing else is open or selected and no field has the keyboard.
- It is not remembered, so the app never opens with its navigation missing. It does not make the window full screen.

## 7. Lines: the shared drawing rules

![Lines, marks, and other components](design/parts2.png)

| Line | Stroke | Meaning |
|---|---|---|
| Solid | 3, hue | Done or planned here |
| Dotted | 2, hue at 75%, 3 on and 6 off | Nothing planned here |
| Dotted, `attention` | 2, 3 on and 6 off | An active Project with no next Action, from today to its target |
| Curve, Action to Goal | 2, hue. Starred 3. Selected 4.5 | This Action serves this Goal |
| Curve, tree | 2.5, hue. Not active 1.5 at 40% | This Project or Routine is under this Goal |
| Curve, Topic to Goal | 1 + 0.8 per linked NeuroBit, at most 6 | This Topic feeds this Goal |
| Today | 2, `text` at 85%, full height | Now |
| Target | A tick of 2 for a Project and 3 for a Goal | The target date |

- A curve is one cubic Bézier. From (x1, y1) to (x2, y2), both control points sit at the middle x, the first at y1 and the second at y2.
- When an Action is selected, curves to other Goals fade to 45%. Curves of done Actions are at 60%.
- Paint order is column tints, grid lines, lines, marks, then labels. A label that crosses a line sits on a patch of the background color with 6 of padding.

| Mark | Drawing |
|---|---|
| Actions done in a week | Filled circle in the hue, with the count in `on_hue`. Diameter is 20 + 2 per Action, at most 40 |
| A past week with none done | Hollow circle, 8 across, 2 point `attention` outline |
| Planned Action | Hollow circle, 10 across, 2.5 point outline in the hue |
| Completed Goal | Filled circle, 18 across, with a check |
| Conversation with a Person | Filled circle, 12 across, `text` |

**When labels collide.** Each line has one row above it (next Action at the left, warning at the right) and one below it (targets). Cut the next Action's label with "…" where the warning begins. A Project that is late, or due too soon to leave room before its tick, has its date after the next Action, on the same row. When two targets on one row are too close, keep the earlier label and show the other on hover.

**What is left to do.** DuoCycle and a Life Aspiration's screen count it in one way, so that a Project and its Goal never disagree. What is ahead is every open Action from today on, and every one that waits for someone else. What is overdue is counted apart, in `attention`, as on a Goal card. The first one ahead is named, or the first overdue one when nothing is ahead, and the counts are of the others. What a Routine will bring is not counted, because it keeps coming.

**Dates that do not fit the calendar.**

| Case | Drawing |
|---|---|
| Target after the last month shown | The line runs to the right edge, with the date and year in the label |
| Target already passed on an active Goal or Project | A tick at today, labeled "Due 12 Jan, 16 days late" in `attention` |

## 8. Components and their states

![Buttons, fields, and pickers](design/parts.png)

The light theme has the same two boards: [`parts-light.png`](design/parts-light.png) and [`parts2-light.png`](design/parts2-light.png).

**States shared by everything you can click.** Focus is a 2 point `accent` ring set 1 away, and it shows only for keyboard focus. Disabled takes no hover, and can still be read: a button is `text_3` on `raised`. What shows a value, such as a checkbox, a star, a field, or a chosen segment, keeps its look, with a chosen segment in `text_2`. While the server is away, that is all there is to see. Pressed looks the same as hover.

### Button

24 high, 10 of side padding, radius 6, `label` at weight 600. In footers it is 28 high. In dialogs and page headers it is 32 high with 16 of padding.

| State | Fill | Text |
|---|---|---|
| Rest | `raised` | `text` |
| Hover | `raised_hover` | `text` |
| Primary | `accent` | `on_accent` |
| Primary, hover | `accent_hover` | `on_accent` |
| Disabled, primary or not | `raised` | `text_3` |
| Saving | No button. "Saving…" in `text_2`, in the same space | |

A screen has at most one primary button, and so does an open dialog. The exception is an empty state's button, which is primary when it is the only thing to do.

### Icon button

28 × 28, radius 6, `raised`. It has the same states as a button. The reorder buttons in Trackers are 24 × 24.

### Field

36 high, 12 of side padding, radius 8, `raised`, no outline.

| State | Look |
|---|---|
| Empty | Placeholder in `text_3`, also while the field has the keyboard |
| Filled | `text` |
| Focus | 2 point `accent` ring |
| Error | 1.5 point `error` outline inside the edge, and the reason below in `error` with the warning icon |
| Disabled | Text in `text_2` |

A text area has 10 of vertical padding and a line height of 20. A date field is 180 wide. A select is a field with a caret, and opens a menu of 30 point rows with the chosen one checked. A select of Projects groups them under their Goals: a 28 high heading with an 8 point dot in the hue and the Goal's title, then its Projects. Over 420 high, the menu scrolls.

An error lasts as long as what it is about. When the text changes, the error goes, or follows the text if the app can tell that it is still wrong. A form that closes takes its error with it. Something that may be a mistake and is still allowed is said in `attention` under the field, with no outline.

The New Action field is 36 high and takes the free width of the header. Inside it, at the right, are the priority and the project as two small selects. When the Action is for a NeuroBit, its name is before them as a 24 high tag, up to 190 wide, with an ×. A click leaves the NeuroBit out. A Person that it is about has the same tag. A day and a time that the title ends with show in a tag too, with a clock, such as "Fri 29 Jan, 15:30", as soon as they can be read. That is when the Action will be, and they are not in its title. "by" and a day at the very end is its deadline, and is last in the same tag: "Fri 29 Jan, 15:30, by Sun 31 Jan". That tag is up to 280 wide. A click keeps all the words in the title. For a title that repeats, such as "Water the plants every Sunday", the tag is **Make it a Routine**, with the repeat icon and no ×. A time in such a title has its own tag beside it, because Return adds the Action at that time. **Make it a Routine** opens New Routine with the title and the days filled in and no Goal. When the Routine is there, New Action is empty with the cursor in it, and "Routine added, Sun" says so. **Cancel** leaves the text as it was, and Return adds a plain Action. [dates.md](dates.md#in-a-new-action) says which words are read. An Action that goes to another day than the open one says "Added to Mon 1 Feb" with **Undo**. An error is at its right, and the field gives it room.

### Checkbox

16 × 16, radius 4, 1.5 point `text_3` outline. Hover turns the outline `text`. Done is filled `done` with a check in `bg`. While saving, it is at 45%. The clickable area is 28 × 28.

### Star

16 wide, icon at 15. Off is the outline in `text_3`. On is filled `star`. When three are used, the rest go to 40% and a click says "Three is the most for one day." On today, every open Action of an earlier day has a star too, in the Backlog and under **Waiting**. A click brings the Action to today with its star, if today has room for one more. One that was a success Action on its Do Date has the outline in `star`, and its tooltip says of which day. Today also lists Actions of another day that a star cannot bring: one that is done, and one that waits and is planned for later. Their outline is at 40%, and its tooltip and a click say "Only Actions of today can be starred. This is one of 29 Jan." A dropped Action has an empty space, and so has a row of a past day that was no success Action. A coming day has stars too. What a Routine will bring has the repeat icon in place of one, until its day begins. A rating is five stars at 12, or 18 in the NeuroBit panel where you set it.

### Segmented control

A `raised` track with 2 of padding. The chosen segment is `accent` with `on_accent` text at weight 600. The others are `text_2`, and `text` on hover. No segment is chosen when a yes or no value is not recorded.

| Size | Segment height | Side padding | Use |
|---|---|---|---|
| Large | 28 | 16 | The view switch |
| Medium | 26 to 30 | 13 | Filters and forms |
| Small | 22 | 10 | Yes and No in the Day footer |

### Tracker inputs

- **Number:** a field of 46 × 26, right-aligned, with the unit after it. An error turns the outline `error` and replaces the unit with the reason, such as "At most 1 decimal place". A saved number that is at least five times the usual one turns the unit into "Usually about 6.8 h" in `attention`, until another is typed. The usual one is the middle value of the four weeks before, without zeros, and takes three values to tell.
- **Scale:** five circles of 15, 4 apart. The chosen point and those before it are full in `accent`, and the others are rings in `text_3`. In the End of day panel the value follows in words, "4 of 5". Read only, the circles are 9.
- **Yes/No:** the small segmented control.
- A recorded value has an × at its right that clears it. The Day footer has no ×, so clear values in the End of day panel.

### Topic

- **Tag:** 24 high, radius 5, `raised`, weight 550. Click to open the Topic page.
- **Picker:** 28 high, radius 6, with a 1 point `text_3` outline. When on, it is `accent` with a check. When five are on, the rest are disabled, with their outline in `line`, and the hint reads "5 of 5".
- **New Topic** is last in every picker, on `raised` with a plus. It turns into a field of 180 × 28. Return makes the Topic and chooses it, and what else is typed in the form stays. The title of a Topic that is there already chooses that one. Escape leaves only the field. While a title is typed, the form cannot be saved and says "Press Return in the new Topic, or Escape.", so that the Topic is not left out. A description can be added on its page.

### Section tab

32 high, 13 of side padding, radius 8. The current one is `raised`, `text`, weight 650. The others are `text_2`. In the Alignment Zone a tab starts with a 10 point dot in the aspiration's hue, and ends with the number of things to fix in `attention`, hidden at zero. The current tab says it in words, "2 to fix". The number is underlined and opens the list of what it counts (section 9.3). If the tabs do not fit, the sentence at the right goes first. After that the tabs scroll sideways, the one exception to the no-sideways rule, with the current one in sight. **All 9** then stays at their right, and opens a menu of every Life Aspiration.

### Action row

29 high, radius 6. From the left: checkbox, star, title, the mark of its note, the icon of the NeuroBit it puts to use, the icon of the Person it is about, the hourglass and "since 5 Jan" of one that waits, time, the deadline, overdue date, row menu, priority (66 wide, right-aligned), and a 10 point dot in the Goal's hue.

| State | Look |
|---|---|
| Rest | No fill |
| Hover | `panel` fill. The row menu button shows |
| Selected | `raised` fill. The row menu button stays |
| Overdue | Its Do Date in `attention` |
| Not done on a past day | What became of it, in `text_3`: "Moved to 29 Jan", "Done 29 Jan", or "Dropped 29 Jan". Nothing while it is still open there |
| Done | Title struck through, `text_3`, weight 400 |
| Dropped | A × in the checkbox's place, title in `text_3` at weight 400, and **Restore** |
| Saving | "Saving…" replaces the priority |
| Failed | The old state comes back, and the reason shows in the row after the title, in `error`, until the next change |

Priority is `text_2` at weight 600. Urgent is `error` and Scheduled is `attention`.

### Goal card

362 × 78, radius 10, 14 of side padding, 10 apart. Filled `card` with a 1.5 point `edge` outline. At the left are the aspiration (`small`), the title, and a status line. At the right are the days to target (`figure_3`) and the seven days of the week. Today the status counts apart what is for today, overdue, and done, and leaves out a count of nothing: "1 today, 3 overdue, 2 done, 1 waiting". On a past day it reads "2 done" or "Nothing done", and on a coming day "2 planned". With nothing today and something planned later this week, it says when: "Nothing today, next on Sat". Otherwise it says what waits, as "Nothing today, 1 waiting", or when something was last done: "Nothing today, last done Wed" in this week, and "Nothing done since 12 Sep" before it.

This week is Monday to Sunday of the open day, the seven days at the right of the card. So a Sunday has nothing later, and what is planned for Monday does not count, as in Week. A coming day looks at the rest of its own week in the same way, "Nothing this day, next on Sat". A past day is a record, and does not look ahead. What a Routine will bring counts as planned, and so does an Action that waits for someone else and has a Do Date then.

The days to target count from the open day, not from today. Once the target has passed they read "3 days late", in `attention`.

A Goal that names a Tracker has a fourth line across the card, in `text`, and is 98 high: "Sleep 7.0 h, average of 23 days in the last 4 weeks". The days say how much the average tells. On a past day it reads "in the 4 weeks to 26 Jan". With a number to reach it is the latest value and that number in place of the average, "Beta users, 8 of 20", and the day of the value unless it is the open one: "Beta users, 8 of 20 on 12 Jan". Before the first value it says "20 to reach". The other cards stay 78.

An Active Project of the Goal that is due within a week, or was due, has a line of its own above that, 20 more: "File the tax return, 2 days left", "due today", or "3 days late" in `attention`. It counts from the open day too. Of several it names the first, "and 1 more". A Project that is further away, and every one on a past day, is left out, so that most cards have no such line.

| State | Look |
|---|---|
| Rest | As above |
| Hot | An Action of this Goal is selected. The outline is the full hue |
| Dry | No Action serves it on this day, and none is planned later in its week. No fill, dashed `attention` outline, status in `attention`. On today and a coming day, the button of its next step is at the end of the first line, 20 high, in short words such as **Add** |
| No active Goal | 52 high, dry style, with the aspiration's name and **Add a Goal**. When it has a Goal that is not started, the status is "Not started: Host twelve dinners" and the button is **Activate**. With a start, it is "Starts 1 Mar: Host twelve dinners", and that Goal comes before one without. Week, Year, and the lists of gaps do the same |

The seven days are Monday to Sunday, each a square of 14 with a radius of 3, 3 apart, under the first letter of its name. The open day has a 1.5 point `text` ring, and its letter is `text` at weight 700. Each kind of day has its own shape, so that none is told by its color alone. On hover, and for a screen reader, the days are in words: "Mon 2 done, Thu planned".

| Day | Look |
|---|---|
| With done Actions | Full hue, with the count in `on_hue` at 12, or "9+" |
| With only planned ones | A ring of 12 in the hue, 2.5 points wide, as on the calendars |
| With nothing | A 1 point `text_3` outline |

### Week chip

22 high, radius 5, 7 of side padding, `label` at weight 550.

| State | Look |
|---|---|
| Today, open | `chip` fill |
| Success Action | Starts with a star |
| Waiting | The hourglass before the title, after a star |
| Planned, after today | `bg` fill, 1.5 point outline in the hue |
| Overdue, in today's column | `bg` fill, 1.5 point `attention` outline and text. Two or more in a row share one chip, "3 overdue", which opens Day |
| Done | A 14 point square in the hue, no text. Its title shows on hover |
| Past, not done | A 14 point square, dashed `attention` outline |

### Tree node

204 × 30 for a Project or Routine, 196 × up to 62 for a Goal. Radius 9. Active nodes have a `card` fill and a 1.5 point outline in the hue. Other statuses have a `bg` fill, a 1 point `line` outline, and `text_2` text. Selected adds a 2 point `text` ring set 1 away. An empty slot is dashed in `line` and reads "Add a Project or Routine".

### Gutter label

The left 216 of a row in Week, DuoCycle, and Year. A 4 point bar in the hue, then the aspiration (`small`), the title at weight 650, and a status line. A status that needs attention is in `attention`.

### Menu, dialog, and drawer

| | Menu | Dialog | Drawer |
|---|---|---|---|
| Use | Changing one thing in place | Creating or editing | The weekly review |
| Size | 300 wide | 480 to 680 wide, centered | 430 wide, full height under the navigation |
| Fill | `panel` | `panel` | `panel` |
| Edge | 1 point `text_3`, radius 12 | 1 point `line`, radius 14 | 1 point `line` at the left, and the shadow |
| Behind it | Unchanged | Scrim | Unchanged and usable |
| Closes with | Escape, or a click outside | **Cancel**, or Escape when nothing is typed | Escape or × |

A dialog has 24 of padding, a title, rows with an 86 point label column, and buttons at the bottom right with the primary one last. A click outside does nothing. When something is typed or changed, Escape and the ⌘ shortcuts do not close the dialog. The buttons give way to "Discard what you typed?" with **Discard ⌘D** and **Keep editing**. Escape again, or typing on, goes back to the form.

A menu opens under its button, and above it when it would leave the window. With room for neither, it opens as low as it fits. The Action menu has ⋯ at its middle, so that it stays over the list and clear of the Goal cards.

### Command palette

560 wide, centered, and 60 from the top. It has the fill, edge, and radius of a menu, and what is behind it is unchanged. The field is 48 high, with its text at 15, over a 1 point `line`. Rows are 36 high with a radius of 6, and the palette is as high as they are, up to ten rows. After that they scroll.

| Part | Look |
|---|---|
| Heading | 30 high, at 12.5 and weight 600 in `text_2`: **Reflect and review**, **Go to**, **New**, and **App**. With an Action or a Goal selected, its title is the first heading, or "3 selected". **End of day** and **Backlog** come next, each while it has something to move. Only while nothing is typed |
| Row | The title at 13.5, and its shortcut at the right at 12.5 in `text_2` |
| Row that changes the selection | The title of the Action or the Goal, or "3 selected", before the shortcut, at 12.5 in `text_2`. Only while something is typed, because the heading says it before. **Move to today**, **Move to tomorrow**, and the next Monday have no shortcut, and say how much is planned on that day in its place, such as "13 planned" |
| Row that moves all of a list | How many it moves, such as "6 still open" or "1 overdue", at 12.5 in `text_2`. Always |
| Row that goes to a Goal or an Action | Its title, and at the right "Goal, active" after the Life Aspiration, or "Action, 29 Jan", at 12.5 in `text_2`. Only while something is typed, and under every command |
| Under the pointer | `raised` fill |
| Highlighted | `raised_hover` fill, title at weight 600. This is the row that Enter runs |
| Saves, while the server is away | The title in `text_2`, and "Server unreachable" in place of the shortcut. It does not run |
| Question | The prompt of the empty field says what is asked, such as "Which Goal?". The answers are rows, with no headings. At the right is what each belongs to or changes, how much is planned on a day, and why a backup was made |
| Nothing fits, no date, or no list of backups | One line in `error` in place of the rows. Half a date is not a mistake until Enter |

### Extensions

A form, 520 wide, with a row for each extension: its name at weight 600, one sentence at 12.5 in `text_2`, and **On** and **Off** at the right. A switch works at once, and the choice is remembered. **Close** or Escape closes the form. An extension comes with LifeOS, adds to an app that is whole without it, and keeps no data of its own.

**Shortcut hints**, on at first. After you do something with the mouse or the command palette that has keys of its own, a line at the top center says so: "Next time: ⌘4 opens Knowledge". It is 34 high and 56 from the top: `panel`, 1 point `text_3`, radius 10. It stays for four seconds, takes no clicks and no keyboard, and is clear of **Undo**.

- It is for the four zones, New Action, the search field, the checkbox and ⋯ of an Action in Day, **Drop** in its menu, the three buttons for several Actions, and the items of the Go and View menus.
- A command of the palette that has a shortcut shows it too, also after Enter.
- The same hint waits ten minutes before it shows again.
- A key, or a press that comes from VoiceOver, shows none. **Add an Action** on a Project shows none either, because ⌘N does not choose the Project.

### Messages

| Case | Look | Words |
|---|---|---|
| Invalid input | Under the field, `error` | What is wrong and what works: "A DuoCycle starts on a Monday. Try 1 March." |
| Save failed | In the row or beside the button, `error` | "Could not move “Book physio”. Try again." |
| Changed elsewhere | 38 high bar on `raised` above the content, with **Reload** | "Someone else changed this review, so the change was not saved." |
| An Action left the list, a Goal, Project, or Routine was dropped, a Life Aspiration was made inactive or active, or a DuoCycle was removed | For five seconds, 38 high above the footer at the right, in Day over the cards, and in the End of day panel and the weekly review drawer while one is open: `panel`, 1 point `text_3`, radius 10 | "Moved to tomorrow", "Moved 3 to tomorrow", "Done today. It is in today’s list." for one of a coming day, "Dropped", "Dropped, with 1 Project and 3 Actions", "“Health that lasts” is inactive, and 2 Routines stop with it", or "“Health that lasts” is active again", with **Undo ⌘Z**. After the next step of a Goal, "“Darken the bedroom” is active", without it |
| A backup was asked for | At the top center, in the place and the look of a shortcut hint, on every screen. "Backing up…" until it is done, and then for five seconds. A failure is in `error`, for ten seconds, and takes more lines when it is long. An open palette covers it | "Backed up at 09:12", or "Not backed up. Docker is not running. Start Docker Desktop, then try again." |
| Server unreachable | 38 high bar in `offline` | "Server unreachable. You are looking at the last loaded data. Changes cannot be saved until it is back." |

### Empty, loading, and failed screens

| State | Look |
|---|---|
| Empty | Centered: a `panel_title` line, one sentence at 15 in `text_2`, and one button |
| Empty part of a screen | One line in `text_3`, such as "No interactions yet. Add the first above." |
| Loading | After 150 ms, shapes in `raised` and `panel` where the content will be. No spinner and no shimmer. After a first load, keep the old content while refreshing |
| Failed | Centered: "Could not load today’s Actions", the reason, and **Try again** |

![An empty day](design/empty.png)
![Loading](design/loading.png)
![Failed to load](design/error.png)
![Server unreachable](design/offline.png)

## 9. Screens

Coordinates are from the left edge of the content, which is 24 from the window's edge.

### 9.1 Day (Focus Zone)

![Day](design/day.png)

The picture is from before **Today** came above **Backlog**.

**Header, 54 high.** Previous and next day buttons around "Thursday, 28 January", which opens **Go to** below. On today, a compass follows, an icon button that opens the Guiding Principles (section 9.5), because the morning starts here. On any other day, **Back to today** is in its place. Then the New Action field, as wide as there is room, and at the far right "6 of 13 serve a Goal", which is left out while there is nothing to count.

**Go to.** The title of Day and of Week has a caret, and opens a panel 300 wide with a date field, where the cursor starts. In Day it goes to that day, and in Week to its week. The field is mostly for looking back. So "18 July" is the last one that there was, and the next one is under it, each in full: "Saturday, 18 July 2026", "Sunday, 18 July 2027". A click opens either, and Return the first. `docs/dates.md` says how each text is read. What is not a date says so on Return, as in **Move to**.

**Action list, x 0 to 650.** Section headings and rows are both 29 high. The sections are, in order:

1. **Today a success if**, with "1 of 3 done". Starred Actions, done or not.
2. **Today**. Open Actions without a star.
3. **Backlog**. Overdue Actions that do not wait, the success Actions of their Do Date first. With two or more, **Move all…** beside the heading opens the choices of **Move to** for all of them.
4. **Waiting**. Every open Action that waits for someone else, whatever its Do Date, the longest wait first. A starred one stays in the first section.
5. **Completed**. Done today without a star.
6. **Dropped**. Dropped today. Neither what waits nor what was dropped has a curve, and "6 of 13 serve a Goal" and the Goal cards leave them out. A Goal card only says how many wait.

Within a section, order by priority (Urgent, Scheduled, P1 to P4, Quick, Reminder), then Do Date, then time, with untimed Actions last. Under **Today a success if**, those with a time come first, by time, and the others follow in this order. It has three rows at most, so they read as the plan of the day, and a time moves an Action up. The success Actions at the top of a day in Week and in the **Today** widget of Raycast have the same order. A section with nothing in it is not shown.

**Goal cards, x 790 to 1152.** One per active Goal. Goals with Actions on this day come first, most open Actions first. The others follow, by target, dry or not. Then one short card per Life Aspiration with no active Goal. The list and the cards scroll together.

**Curves, x 650 to 790.** From each linked Action's dot to its Goal card. Unlinked Actions have a `none` dot and no curve.

**Footer, 58 high.** **End of day** opens the panel below. Then up to four Trackers and a one-line reflection. With more than four active Trackers, show the first three and "5 more", which opens the panel. Enter leaves the field, and leaving it saves the reflection. At the right in the field is "Saved" for three seconds after a save, or "Not saved yet" when one failed or has to wait (section 10).

While the panel is open, only **End of day** is left in the footer, in the same place, so that each control is there once. Its caret points down, and it closes the panel. What was typed in the footer is saved as its fields go. It goes on in the panel, also a number that cannot be saved, with its error.

| Click | Result |
|---|---|
| A row | Selects it, and lights its Goal card |
| A row with ⌘, or with ⇧ | Selects it too or takes it out, or selects every row up to it |
| The checkbox | Completes or reopens the Action |
| The star | Adds or removes the success star |
| A Goal card | Opens its Life Aspiration with the Goal selected |
| The row menu | Opens the Action menu |
| The note mark | Opens the Action menu, which has the note. The tooltip has it too |
| The NeuroBit icon | Opens the NeuroBit |
| The Person icon | Opens the Person. The tooltip has the name |

**Several Actions.** While more than one is selected, a bar like the one with **Undo** is over the cards at the bottom right: "3 selected", **Move to…**, **Complete**, and **Drop**. **Move to…** opens the choices of **Move to** for all of them, the same as **Move all…** of the Backlog. No row has its ⋯ button then, but for the one under the pointer. For VoiceOver, each row says whether it is selected, and has the actions "Select too" and "Take out of the selection". The number that is selected is announced.

Each button changes the ones it is for, and says how many that is when it is not all of them, such as **Drop 2**:

| Button | Changes | Leaves as it is |
|---|---|---|
| **Move to…** | Open ones. One that waits goes on waiting | Done and dropped ones, one that is there already, and one whose Routine has an Action on that day. The last stays selected, and a line says why it stays |
| **Complete** | Open ones, also those that wait. On a past day, they were done on that day | Done and dropped ones |
| **Drop** | Open ones, also those that wait | Done and dropped ones |

A Routine that is still to come is in none of them. On a past day the bar has only **Complete**, because the day is a record. All of them change or none does, so a failure leaves no half. One ⌘Z brings all of them back, each star in its place, and selects them again.

**Other days.** A past day shows **A success if**, with "2 of 3 done", then **Completed**, **Not done**, **Waiting** for what waited by then and still does, and **Dropped**. An Action dropped on a later day stays in its place there. An Action that was moved or done later stays too, as not done, and says what became of it. The stars can be read and not pressed, there is no New Action field, and the menu is hidden. The record can be corrected: the checkbox says whether an Action was done that day, and the footer and the End of day panel take the values and the reflection as they do today. A coming day shows **A success if**, with how many are starred, then **Planned**, and **Waiting** for the ones of that day. Its stars can be set ahead, up to three. Moving or dropping such an Action before the day takes its star, as a change of plan. A new Action gets that day as its Do Date, and the footer reads "Trackers open on the day."

**Nothing planned.** "Nothing planned for today" and one sentence take the place of the list, beside the Goal cards. Only with no Goal cards either is it the centered empty state of section 8.

**The next step of a Goal.** A Goal with nothing planned has one button that leads to an Action, here, in Week, in the Life Aspiration's footer, and in the lists of what needs attention. The first of these that the Goal has decides it:

| The Goal has | Button |
|---|---|
| An Active Project, first one with no next Action | **Add an Action** |
| A Planned Project | **Activate Darken the bedroom**, with its title |
| An Active Routine with no days | **Set days**, which opens its form |
| A Project on hold | **Activate Darken the bedroom** |
| A paused Routine | **Resume Spanish lesson**, with its title |
| None of these | **Add a Project** |

A long title is cut, with all of it on hover. The button on a Goal card has room for **Activate** and **Resume** only, so the name is on hover, and after a press "“Darken the bedroom” is active" says what it was. After a step the button shows the next one. **Add an Action** opens Day with New Action focused and the Project chosen. The day is the one you are looking at: the open day, today in this week, the Monday of a coming week, and today from every other screen.

**Action menu.** Opens from the row's ⋯ button, or with Enter on the selected Action. The cursor starts in the date field of **Move to**. What you change shows in the row, and the menu stays open for the next change. Only moving, dropping, waiting, and the Notable dialog close it.

![Action menu](design/menu.png)

The picture is from before **Title**, **Priority**, and **Drop**.

- **Title:** Return saves it, and so does any other change in the menu, closing it, and quitting. Until then, "Press Return to save." is under the field. A title that is too long stays in the field with its error, also after the menu closes. A field left empty goes back to the title. The field grows, so that a long title can be read in full.
- **Note:** what the Action says beside its title, over any number of lines. It is right under the title, with "Note" as its hint and no heading, so that the menu keeps its height. It grows to eight lines and then scrolls. It saves on leaving the field, and in the same ways as the title. Return starts a new line.
- **Move to:** Today, Tomorrow, next Monday, or a date, which has its own line and also reads a day such as "tomorrow", "Friday", or "next Friday". On Return, the line under the field says what is wrong: "February has no 31st.", or "Not a date. Try 1 May." for any other text. Today is there only for an Action from another day, such as one in the Backlog. All of it is hidden for a done Action. Each day is 42 high with "14 planned" under its name, and a typed day has the same after it: "Friday, 29 January, 14 planned". That counts what the day still has to do: its open Actions, with the ones that a Routine will bring in the next 26 weeks. It leaves out what is done or dropped, what waits for someone else unless it has a star, and, for Today, the Backlog.
- **Time:** a time of day, such as "15:30" or "3:30 pm". It saves in the same ways as the title. Return says "Saved" at the right in the field, and an empty field clears the time. Text that is not a time is still there when the menu opens again, with "Such as 15:30 or 3:30 pm." under it. The row shows it after the title, as "15:30". Moving the Action keeps it. It is hidden for a done Action.
- **Reminders:** a macOS notification with the title, at the time of each Action. They are for all Actions with a time, or for none, so that you never wonder which one will speak up. They are off until you choose **Remind me at the time of each Action**, which is under **Time** in an open Action with a time, and in the **LifeOS** menu, where you also turn them off. macOS asks for permission then, not before. If it is refused, the app says so and everything else works. What is done, dropped, or waits for someone else gives none, and neither does what is overdue. The soonest 60 are given to macOS, which shows them also while the app is closed. Only prod reminds: see [releasing.md](releasing.md).
- **Deadline:** the last day on which doing it still counts. It is beside **Time**, reads the dates of **Move to**, and saves as the time does. What Return would save, and what is wrong, show under the two. With a Do Date after it, "It is planned for after its deadline." is there in `attention`. The row says "Due 5 Feb" in `attention` when that is at most 7 days away, or when the Do Date is after it, and "Was due 5 Feb" in `error` once it has passed. Otherwise the row is silent, so that a second date is not taken for the Do Date. The word "Due" tells it apart from the date of an overdue Action. It is hidden for a done Action.
- **Priority:** a select of all eight. It is beside **Project**, so that the menu keeps its height.
- **Coming Routines:** on a day after today, a Routine that comes on that day has a row with the repeat icon in the star's place. It can be selected and not changed. It becomes an Action when its day begins.
- **Missed Routines:** once a Routine with days has come again, the Action it left open on an earlier day is no longer in the Backlog. One that comes every month stays there until the next month has brought it again. A day of the week on which LifeOS was not opened brings nothing, also not later, so that missed days do not pile up. A day of the month does, because it is often a bill: when LifeOS is next opened, the last such day that passed brings its Action, in the Backlog with its own date. Days from before the Routine was made, or while it was paused or its Goal was not active, bring nothing.
- **Project:** a select of "No project" and the active Projects under their Goals. New Action has the same one. While no Project is active, the list says "A Project links an Action to a Goal", and under each Goal that is active or not started it has **Add a Project**, after **Activate Find a pool** for each planned one. The new Project is active at once and is chosen, because an Action waits for it. Without such a Goal, **Add a Goal** is there for each active Life Aspiration, and without one of those **Add a Life Aspiration** opens the Overview. What is typed in New Action stays through all of this. For an Action that came from a Routine, it is plain text with the Routine's name.
- **Topics:** the picker, with "1 of 5". Each click saves.
- **Choose a Person** sets the one that the Action is about, by name, or "No Person". It is a row like the one for the NeuroBit, and is there once you have a Person.
- **Mark waiting** says that the next move is someone else's, since today, and puts the Action under **Waiting**. With a Person it reads **Mark waiting on Priya Nair**. There is no field for whom, because the Person of the Action says it. "Waiting on Priya Nair" with **Undo ⌘Z** shows for five seconds. On one that waits, it reads **Stop waiting**. A done Action does not have it.
- **Choose a NeuroBit** sets the one that the Action puts to use, from all of them by title, or "No NeuroBit". The row then has its icon and name. It is a row and not a field, so that the menu still fits a window 780 high. In a lower one, the menu scrolls.
- **Mark notable…** opens the Notable dialog. On a Notable it reads **Unmark notable**, and **Edit note** is above it.
- **Done on 28 Jan** completes an overdue Action on its Do Date, for one that was done and not checked off. An Action completed after its Do Date has it too.
- **Drop** lets the Action go. A done Action does not have it.

**Log interaction.** When an Action about a Person is completed, "Done" shows for five seconds with **Log interaction** and **Undo ⌘Z**. The first opens the Person with the title as what you talked about, ready to change, and the day it was done. It adds nothing until you press Return there, because not every Action about someone is a talk with them. What was already typed there stays.

**Undo.** ⌘Z takes back the last change to an Action or to a Tracker value, the drop of a Goal, a Project, or a Routine, and the change of a Life Aspiration to inactive or active (section 9.6), and the removal of a DuoCycle (section 9.3). For an Action, that is adding, moving, dropping, restoring, completing, a star, and everything in the menu but the Notable. A change to several Actions at once, such as **Move all…** of the Backlog, is one change. An Action that moves back or is restored this way gets its star back in its place. Pressing it again takes back the change before that. While there is typing to take back in the field with the keyboard, ⌘Z does that first. The Action is then selected, or "Moved back to Mon 1 Feb" says where it is. Taking back a new Action drops it, because nothing is deleted. A Tracker gets the value it had before, or none, and "Sleep is 7.4 h again" says so. With the End of day panel open, ⌘Z takes back values and what **Move all…** there moved, and no Action behind it. Undo ends with a change to anything else and on leaving Day for another screen. There is no redo.

**End of day panel.** 660 wide, above the footer at the right, for today and past days. It holds all Trackers in two columns, a four-line reflection, **Edit Trackers**, and **Done ⌘↩**. Tracker values save as you enter them. The reflection saves on leaving the field, and on every way of closing the panel. So **Done** is the only button that closes it, and it is never off. ⌘Enter does the same, also with the cursor in the reflection, where Enter starts a new line. The footer below then says "Saved", or "Not saved yet" when it could not be saved.

Under the reflection, "7 still open" says what the day leaves, with **Move all…** beside it, which opens the choices of **Move to**. For today, that is the open Actions of the day and the Backlog. For a past day, it is the ones of that day that are in the Backlog. What waits for someone else is not in it. Where they went shows at the right of that line for five seconds, with **Undo ⌘Z**, and so does every other message while the panel is open. The line is not there when nothing is open.

![End of day](design/eod.png)

The picture is from before the footer kept only its title.

### 9.2 Week

![Week](design/week.png)

**Header, 46 high.** In the gutter, previous and next week buttons around "25–31 January", which opens **Go to** (section 9.1). A week of another year has the year too: "13–19 July 2026". When another week is open, **Back to this week** is under the range. Then the seven days, each with its number and "3 of 3" success Actions done, or only the number on a day without a star. Today is filled `accent` with round top corners. Clicking a day opens it in Day. **Week** in the view switch opens the week of the day that is open in Day. From today, or from any other screen, it opens the week that Week showed last, until the date changes. Pressed in Week, it goes to this week.

**Columns.** The gutter is 230. In the current week a past day is 84, today is 220 or less in a narrow window, and the coming days share the rest equally. If no days are left, today takes the rest. In any other week all seven are equal.

**Rows, in this order:** each active Goal, grouped by Life Aspiration in creation order, then by target. Every screen but Day lists Goals in this order. A Life Aspiration with no active Goal, with **Add a Goal** in today's column. A Goal with nothing planned has the button of its next step there. In a coming week both are in Monday's column. A Goal that is not active has a row in each week with Actions for it, so that no Action of the week is left out. It says "Completed, 7 done", "Dropped, 7 done", "Not started, 1 planned", or "Starts 1 Mar, 2 planned", asks for no plan, and has no dotted line once it is over. Last, "Upkeep", with every Action not linked to a Goal. A row is at least 60 high, and otherwise 25 per chip plus 12.

- The Goal's line runs at the height of the first chip. It is solid up to the last day with an Action and dotted after.
- Past days show done and not-done squares. Today and later days show chips.
- An Action that waits is a chip on its Do Date with the hourglass before its title, so that there is time to ask again. Its hover text and its name for VoiceOver say "waiting on Priya Nair since 20 Jan", or "waiting since 20 Jan" when it is about no one. After its Do Date it is neither overdue nor not done.
- Overdue Actions sit first in today's column. Today's finished ones are squares below the chips.
- Upkeep shows at most 3 chips, then "2 more", which opens Day.
- The status reads "7 done", "2 planned" when nothing is done yet, or "1 done, nothing planned" or "Nothing planned" in `attention`. A row with only overdue Actions has none, and neither has a past week with nothing done.

**Trackers.** Under the Goals, one 23 high row each. The gutter has the name and the week's average or count. Number shows a bar of the value against the week's largest and the figure. Scale shows five dots, and Yes/No a check and "Yes", or "No". A day with no value is blank, and shows "Add" on hover. Clicking a day's cell opens that day, where the value can be set. An average or count of no values is left out. Archived Trackers with values this week show too, with "archived" after the name.

**Footer, 74 high.** "Weekly review", the week it is of, and "2 of 5", without the count while no step is checked. Then the five steps, **Open review** with what there is to read in it under the button, "Notes, 3 reflections", "Notes", or nothing, and **Complete**. Under steps 2 and 3, "1 to fix" is underlined in `attention` and opens the list of those aspirations or Projects (section 9.3). They are missing now, so a week that is over has neither count, here and in the drawer: from its end when its review is complete, and otherwise one week later, as with the link of step 5. Under step 5, "2 to plan" counts the active Goals with nothing planned in the week after the one of the review, and opens that week, where their rows say so. In the drawer it reads "2 Goals with nothing planned". Once they all have something, "Open it", or "Open 1–7 February", leads there. It does not check the step, because planning is done over there. Once that week is over, there is no link. A week that has not begun has no review of its own, so there the footer and the drawer stay on this week's, where **Plan next week** is a step.

**The next Action of a Project, in the review.** In the list of step 3, **Add an Action** opens a line for it in place of the row, with a title and a Do Date, so that the review goes on. The day starts as the first of the open week, or today, and reads as in every form. A day, a time, or a deadline in the title counts, as in New Action. Return or **Add** adds it, and "“Compare three races” is added to Monday, 1 February." stays under the list. What is typed is kept when the list closes. Everywhere else that button opens Day.

**Weekly review drawer.** Opens from **Open review**, and closes with its × or Escape. While it is open, only "Weekly review" is left in the footer, in the same place, so that nobody takes the steps for two lists. The drawer has the steps, with "1 Project with no next Action" in full, and beside it "1 Routine that is not done" when there is one, what was done, the week's reflections, and the notes, which take the height left over. "What you did, 19" lists the Actions of the week under their Goals, and Upkeep last. What was done on several days, such as what a Routine brings, is one line with "Mon, Wed" at the right, or "5 days" for more than three. The notes save on leaving the field, the drawer, or the week. "Saved" and "Not saved yet" (section 10) are at the right of their heading.

![Weekly review](design/review.png)

The picture is from before the footer kept only its title.

When the review is complete, the steps and notes are read-only. "Complete" in `done` and **Reopen** replace the button. Completing does not need all five steps.

**Empty week.** The rows stay, with dotted lines. With no Life Aspirations and no Actions in the week, show "No active Goals yet" and **Open the Alignment Zone** in the middle. If the week has Actions, they show in the Upkeep row, and the same words and button go in a 48 high bar under the calendar.

### 9.3 DuoCycle

![DuoCycle](design/duocycle.png)

**Calendar.** The gutter is 230, and 8 equal weeks fill the rest, lined up under the time strip.

**Priorities.** One lane of 78 per priority. The gutter has a checkbox for achieved, the priority, and its Goal. Under them, a Goal with a number to reach says how close it is, "8 of 20". A Goal that is not started says "Not started", or "Starts 1 Mar", in `attention` where the others warn that nothing is planned. The number is on the Goal and not on the priority, because the Goal goes on after the DuoCycle and has the Tracker. A priority without a Goal has a 52 high row and no line. During week 1, **Edit** follows the heading and opens the DuoCycle form with the start date fixed. From week 2, the heading ends with "Locked since 11 January" in `text_3`. After it, **Last DuoCycle** opens the one before, once there is one.

**Other active Goals.** One lane of 76 per active Goal that no priority names, with "Due 31 Mar, 8 of 20" under its title.

In each lane:

- A circle per past week and this week, with the number of done Actions. Weeks that began before the Goal was created are left out, unless something was done for it.
- A solid line from the day the Goal was created, or from the start of the DuoCycle, to the last planned Action, then dotted.
- A hollow dot per planned Action. The first is named, then what else is left to do: "and 2 more, 1 overdue".
- At the right, "Nothing planned after 5 Feb", or "Nothing planned". With something planned after the DuoCycle, "Nothing from 5 Feb to 9 Mar" or "Nothing before 9 Mar". A Goal with an Active Routine that has days gets neither, because the Routine keeps coming.
- Below the line, each Project target inside the DuoCycle, with its status if it is not active.

**Footer, 184 high.** At the left, **Needs attention**: active Projects with no next Action, active Goals with nothing planned, active Routines that come on no day and were not done for four weeks, and Life Aspirations with no active Goal. Nothing under an inactive Life Aspiration is in it, and a priority or Goal there has no amber words. A Routine counts from four weeks after it was made, and not while an Action of it is open. Under a Goal with nothing planned it is left out, because the Goal's own row leads on. One without a Goal is never in it, because no Goal misses it, and its row in Overview says when it was last done. Each has one button that fixes it: **Add an Action** for a Project, the next step for a Goal (section 9.1), **Set days** for a Routine, and **Add a Goal** or **Activate** for a Life Aspiration. With no Goal that waits to begin, **Make Life Aspiration inactive** is beside **Add a Goal**, because who has just let go of the last Goal may want one commitment fewer, and not another. The main button stays last, under those of the other rows. The cards of Day and the rows of Week and Year have room for that one only, and so has **Needs attention** in a window too narrow for 120 points of the title beside both. The counts in Week, the tabs, and the Overview open this same list, with only what they count. Show three, earliest target first and the Routines after them, then "2 more", which opens the full list as a menu. If there is nothing, say "Every Goal has a next Action." At the right are the 8 weekly reviews and "The next DuoCycle can start on Monday, 1 March." with **Plan it**. Once it is planned, that reads "The next DuoCycle starts on Monday, 1 March." with **Edit**, which opens the form, and **Plan another**, which plans one after the last there is. All of them are in Year (section 9.4).

**No DuoCycle.**

![No DuoCycle](design/nocycle.png)

If one is saved and has not begun, the title is "Your DuoCycle starts on Monday, 1 March", and the sentence lists its priorities, with **Edit** and **Plan another** under it.

**A DuoCycle that is over.** A menu of 400 with its days, "1 of 3 achieved", and every priority with its Goal and "Achieved" or "Not achieved", so that a plan can be held against what became of it. Earlier and later buttons at the right go through all that are over. The checkboxes work, because something can turn out achieved a week later. A Goal opens its page. It opens from **Last DuoCycle**, from Year, from the annual review, and from a search.

**Its review.** Under the priorities, below a line, is "Review" with **Complete**, over one field of four lines that grows with the text up to 10,000 characters and asks "What worked in these weeks, and what will you do differently?". A complete one says "Complete", is read-only, and has **Reopen**. Text saves on leaving the field, on going to the DuoCycle before or after, and on closing the menu, with "Saved" and "Not saved yet" (section 10) beside the button. It is only there once the DuoCycle is over, because until then the priorities can still turn out either way, and it does not bring together the notes of the weekly reviews, which are a press away in Week. Nothing reminds you of one that is not written.

**DuoCycle form.** 680 wide. A start date, and three priorities with an optional Goal each. The second and third are optional. The Goals to pick from are the active ones, then the ones that are not started, with "Not started" at the right, because the next eight weeks can be the reason to begin one.

Until its first day, a DuoCycle can move to another Monday, and its form has **Remove** at the left. From then on its weeks are a record that reviews look back on, so the start is fixed and **Remove** is gone. Removing takes along priorities that you wrote. It asks nothing, as with a drop: "Removed the DuoCycle from 21 Jun" with **Undo ⌘Z** is the way back, on the screen where you removed it.

![New DuoCycle](design/duonew.png)

| Mistake | Message |
|---|---|
| Not a date | "Such as 1 March or 2027-03-01.", as a hint |
| A day that its month does not have | "February has no 31st." |
| Not a Monday | "A DuoCycle starts on a Monday. Try 1 March." |
| Overlaps another | "This overlaps the DuoCycle of 4 Jan – 28 Feb." |
| No priority | "Name at least one priority." |

### 9.4 Year

![Year](design/year.png)

**Header, 46 high.** Previous and next year around "2027". At the right, "Focus for 2027" and what the annual review of 2026 has under **Next year's focus**, on one line. Clicking it opens that review. With none, **Set a focus for 2027** is there, which opens that review with the cursor in the field, because nothing else says that the focus of a year is in the review of the year before. A year that is over says "Where each Life Aspiration lands".

**Calendar.** The gutter is 230, and the 365 days fill the rest. The current DuoCycle is a `panel` band down the full height, and today is a line.

- **DuoCycles, 60 high.** The current one is filled `accent`. Clicking it opens DuoCycle. Past DuoCycles are `raised` with "2 of 3", and clicking one shows its priorities (section 9.3). Each planned one is `raised` with its start date, and clicking it opens its form. Every eight weeks still to come that no DuoCycle has a day of are a dashed slot with their start date, also between two that are planned. Clicking one plans a DuoCycle from that day. So the DuoCycles of a year can be planned in one sitting, in any order.
- **Fixed dates, 44 high.** The days after today that the calendar sets: an open Action with the priority Scheduled on its Do Date, and a deadline, "File the taxes, due 30 Jun". An Action on its deadline has one mark. A Routine has none, because it comes again, and today's are in Day. The mark is that of a planned Action, in the hue of its Goal. There is one line however many there are, and none without any, so that the Life Aspirations stay in sight. Dates less than 14 apart are one mark, "Mum arrives +1, 12 Mar". The label is at the right of the mark, or at the left where the next one is too close and there is more room. It loses the day, then the end of the title, and is left out before it covers another. Hovering has all of it. Clicking one opens the day of the Action, with it selected. A mark of several opens a list of them first.
- **Life Aspirations.** At least 62 high, and otherwise 44 per Goal plus 12.
- **An active Goal** is a ribbon in the full hue, 34 high, from today to its target. Its right corners have a radius of 7.
- **A Goal not started** is a dashed outline, from its start when it has one.
- **A completed Goal** is a check at its target date, because the app keeps no completion date.
- **The label** has the title, target, and "after 2 more DuoCycles". It goes inside the ribbon in `on_hue` when the ribbon is over 400 long. Otherwise it is 10 to the right of its mark, or 10 to the left where there is no room on the right. Outside a ribbon it covers no mark and does not cross today's line: early in the year, where neither side has room, the label of a completed Goal starts 12 past that line. A label too long for every place loses the end of what follows the title, down to 80, and then the end of the title.
- **Dropped Goals** are not shown, because Year is about where each Life Aspiration lands. The annual review lists them.

**Footer, 86 high.** Goals completed, priorities achieved in the DuoCycles that have begun (left out when none has), weekly reviews complete, Notables, and **Open** for the annual review. The reviews are out of the year's weeks. In the year that LifeOS was first used, they are out of the weeks from the first one with anything in it, "28 of 40 weekly reviews, since 30 Mar", so that the weeks before do not look missed. A year before that has no such count. Clicking Notables opens Remembrance for that year.

**Annual review.** A page with a back button, the year, and **Complete**.

![Annual review](design/annual.png)

The left column has Highlights, Lessons, and Next year's focus. Above them, "Focus for 2027" shows what the review of the year before set, read-only. Without one, **Set a focus for 2027** is there too, unless the year is over. If the review that it opens is complete, a line over the field says to reopen it. Each of the three is six lines, growing with the text up to 10,000 characters. Text saves on leaving the field, and on leaving the screen or the year. "Saved" and "Not saved yet" (section 10) are in the header. The side panel has the year's totals, with the same count of weekly reviews, completed Goals, "Goals dropped 1" in `text_2` with the ones you let go that year and only when there are some, DuoCycles with the review of each under it in `text_2`, Notables by kind, and Trackers. A DuoCycle opens as in Year. A Tracker shows its average, or "yes on 18 of 24 days", and 12 monthly bars of 9 wide and at most 26 high. A bar says on hover and for VoiceOver what it stands for: "March, 1 of 2 days", "March, 7.0 h, average of 25 days", or "March, 3.3 of 5, average of 25 days". One from fewer than 7 days with a value is paler, `text_3` at 70%, because one good day can make it the tallest. A complete review is read-only, with **Reopen**.

### 9.5 Alignment Zone: Overview

![Alignment overview](design/overview.png)

The first tab. It has no time strip.

- **Purpose** at 26, at most 900 wide. **Edit** opens it.
- **Pillars** in one line, 30 high, as plain text at weight 600, because they cannot be pressed. **Edit** opens them with the Purpose. **Guiding Principles** after them opens the page below, and is there without a Pillar too.
- **Life Aspirations**, 58 high each: title, why it matters, active Goals, and "2 to fix", "Nothing left out", or "Inactive". "2 to fix" is the count on its tab, and opens the list of them. An active one with no active Goal has that to fix, so "Inactive" is only for one that you made inactive.
- **New Life Aspiration**, with a title and why it matters. Enter creates it.
- **Upkeep**, with "Routines that serve no Goal, such as “Take the bins out” every Tuesday." under its heading. It is here because no Life Aspiration has these Routines, and their Actions are in the Upkeep row of Week. Each has a row of 58: the repeat icon, the title, its days, when it was last done, then what it does today or **Add today**, as in the tree (section 9.6), and **Edit**, **Pause** or **Resume**, and **Drop**. Dropped ones are last. **New Routine** under them opens the form with no Goal chosen. **Undo ⌘Z** of a drop is here too. The section is also there with no Life Aspiration, because a chore needs none.

**Editing Purpose and Pillars.** A 560 wide dialog titled "Purpose and Pillars". A three-line text area for the Purpose, then one field per Pillar with an × at its right, and **Add Pillar**, which is hidden at six. The hint is "Two to six work best." Buttons are **Cancel** and **Save**. Errors go under the Pillar: "A Pillar is required", "Already a Pillar", "Longer than 60 characters".

**Guiding Principles.** A page of its own, with no time strip and no tabs. Its header is 54 high, with a back button, the title, and **Edit** at the right. The back button leads to Day when Day opened the page, and to Overview otherwise. A look from Day does not change where **Alignment Zone** leads next. The text is set for reading: 16, with 7 between the lines, at most 660 wide, in the middle. It is Markdown, with the [extended syntax](https://www.markdownguide.org/extended-syntax/): tables, code blocks, footnotes, links to headings, definition lists, strikethrough, task lists, emoji names, highlight, subscript, superscript, and web addresses as links. A single line break stays a line break. Headings are 26, 22, 18, 16, 14.5, and 14, at weight 650. Code is in the monospaced font of the system, on `raised`, without colors for its language. An image is a link to it, because the page loads nothing from the network. The boxes of a task list only show what the text says. Text can be selected within one paragraph, heading, or cell. **Edit** opens a 720 wide dialog with one text area of 16 to 22 lines, which then scrolls, and a line under it with examples of Markdown. Hyphens stay hyphens there, although macOS makes dashes of them elsewhere. Nothing reminds you to read it. When someone else changed the page, **Save** says so and keeps what was typed. Empty, it asks "What do you live by?", with **Write your Guiding Principles**.

**Empty.** "What is your life for?" in place of the Purpose, with **Write your Purpose**. With no aspirations: "Your Goals go under Life Aspirations, so start with one.", and a sentence that says what each of the two is.

### 9.6 Alignment Zone: one Life Aspiration

![A Life Aspiration](design/aspiration.png)

**Tabs, 48 high.** Overview, one tab per aspiration, and why it matters at the right. The tab of an inactive one has its title in `text_3` and no count, and says "Inactive" when it is the current one.

**Tree.** Goals at x 0 to 196, and Projects then Routines at x 234 to 438. Rows are 38 high, with 10 between Goals. Order Goals as Active, Not started, Completed, Dropped, then by target. Not active, completed, and dropped ones are quiet. An active Goal with nothing planned has the dry look of its card, a dashed `attention` outline and no fill, and says "Nothing planned".

What is selected scrolls into sight, also when the arrow keys, a search, or another screen chose it.

**Calendar, x 452 to the edge.** Two scales side by side. "This DuoCycle" runs from this week's Monday to the end of the DuoCycle, on a `panel` band with 78 per week and never less than two weeks. The weeks get narrower where that would leave the months less than 120 together. "After it" gives the ten calendar months that follow an equal share of the rest. With no DuoCycle, the first part is the next four weeks and is titled "Next four weeks".

| Row | Drawing |
|---|---|
| Active Project with Actions | Solid to its last planned Action, then dotted to its target. Hollow dots for Actions, and the first one named with what else is left to do, in short: "+2, 1 overdue". A click on the count lists the Actions |
| Active Project without | Dotted `attention` line, "No next Action", and **Add one** |
| Active Routine | A dot for each day it is on until the end of the DuoCycle, and **Add today**. Once added, "Added for today" in `done`. When it has coming days, the dots run 13 above the middle of the row and the words are under them, so that no day is covered |
| Active Routine of a Goal that is not active | Quiet, like a paused one, and with no **Add today**. "Starts with the Goal" before the Goal is active, and "Stopped with the Goal" after. "Starts 1 Mar" when the day is known, by the later start of the two |
| Active Routine of an active Goal, when the Life Aspiration is inactive | The same, with "Stopped with the Life Aspiration" |
| Planned, On hold, or Paused | Dotted line and its status in `text_3` |
| Completed or Dropped Project | Its status in `text_3`, no line. After the other Projects, completed ones first |
| Dropped Routine | "Dropped" in `text_3`, no line to the target, because it does not come back. After the other Routines |
| Goal | A 3 point tick across all its rows at the target, with the date |

**Add one** opens Day on today with the New Action field focused and the Project already chosen.

**Make Life Aspiration inactive** is under the last row of the tree, because the footer is about one row of it. A Goal can be selected beside it, so the button says what it is about, and the message names it. It asks nothing, and "“Health that lasts” is inactive, and 2 Routines stop with it" has **Undo ⌘Z**, here and in Day when you go there next. The lists of what to fix have the button too (section 9.3), so its undo also works in Overview, Week, and DuoCycle. An inactive Life Aspiration asks for nothing: it has no count on its tab, no `attention` on this screen, no cards in Day, and nothing in Week, DuoCycle, Year, and the reviews. Its Goals, Projects, and Routines keep their status, and the tree shows them as before. The Actions that are on a day already stay there. In place of **Make Life Aspiration inactive** is then **Make Life Aspiration active**, with "It asks for nothing until then."

**Footer, 58 high.** The selected Goal, Project, or Routine, in two lines of 18. The first has its title, kind, status, and target. The second, in `text_2`, says how it is going: "Last done Tue 26 Jan, Open a savings account", or "Nothing done yet". A Routine also has "Done 9 times in the last 4 weeks", the 28 days that end today, so that "Last done today" does not pass for every day. It counts, and is no streak to protect: a missed day takes nothing away. With none in those weeks it is left out, because the last day says so. A Goal that names a Tracker has its measure before that, in the words of its card. At the right are its actions.

| Item | Status | Buttons |
|---|---|---|
| Goal | Not started | Edit, Activate, Drop |
| Goal | Active | Edit, Complete, Drop. With nothing planned, its next step comes first (section 9.1), which is **Add a Project** when it has nothing to begin with |
| Goal | Completed or Dropped | Edit, Activate |
| Project | Planned | Edit, Activate, Hold, Drop |
| Project | Active | Edit, Hold, Complete, Drop |
| Project | On hold | Edit, Activate, Drop |
| Project | Completed or Dropped | Edit, Activate |
| Routine | Active | Edit, Pause, Drop |
| Routine | Paused | Edit, Resume, Drop |
| Routine | Dropped | Edit, Resume |

**Add a Goal** is always last and primary. A Project also has **Actions**. A Goal and a Project have a ⋯ button for what is used least: **Mark notable…**, and for a Goal **Topics…**, which opens the picker as a menu. An active Goal has **Add a Project** and **Add a Routine** first in it. That leaves room for both facts of a Goal in a window of the size it opens at, also beside a next step such as **Activate Darken the bedroom**.

**The Actions of a Project.** The count in the calendar and **Actions** in the footer open a list, 400 wide and at most 460 high. **To do** has what is ahead by day, then what is overdue. **Done** has every one that is done, the latest first, however long ago. The checkboxes work, and a click on a title opens its day with the Action selected. Dropped ones are not in it. The server reads all the Actions of one Project for this, because the app holds only the done ones of the last weeks.

**A start.** The forms of a Goal and of a Routine have an optional **Starts** under the target and the days. Beside the empty field of a Goal, **After this DuoCycle** fills in the day after this DuoCycle, or **With the next DuoCycle** the first day of the next one once it is planned. The Goal becomes active by itself, with no question on the day, because you already decided, and because LifeOS may be closed then. Until that day the Goal and its Routines say "Starts 1 Mar", and what the Routines will bring shows from there on. A Goal that has begun has no **Starts** in its form.

**Dropping a Goal, a Project, or a Routine.** It asks nothing, because "Dropped" with **Undo ⌘Z** is the way back. Each takes along what is unfinished under it, so that nothing asks for work on what you let go. For a Project or a Routine, that is its open Actions, also those of the Backlog. For a Goal, it is its Projects that are planned, active, or on hold, and the open Actions of all its Projects and Routines. A Routine under a dropped Goal keeps its status, and says "Stopped with the Goal". One that you dropped before says "Dropped", also after the Goal is back. "Dropped, with 1 Project and 3 Actions" says what went, and the day lists the Actions under Dropped. The missed Actions of a Routine that has come again since are dropped too. The count and the day leave them out, because no list had them (section 9.1). One undo brings everything back as it was, with its stars, and nothing that was done or dropped before. That is the only way back to Not started and Planned. It works on this screen, and in Day when you go there next. A change to anything else, or leaving for another screen, ends it. **Activate** starts the one Goal or Project, **Resume** the one Routine, and neither brings back what went with it.

**No Goals.** "No Goal serves this yet", "What would make “A home people visit” truer by the end of the year?", **Add a Goal**, and **Make Life Aspiration inactive**. When it is inactive: "This Life Aspiration is inactive", "“A home people visit” asks for nothing until you make it active.", **Add a Goal**, and **Make Life Aspiration active**, which is then the primary one.

![No Goals](design/aspiration-empty.png)

**Forms.** All use the dialog.

![New Goal](design/goalnew.png)

| Form | Fields |
|---|---|
| New Goal | Title, Target, Topics (optional), Tracker (optional, a select of the active ones, not there while there are none). "3 to 12 months away works best." A Number Tracker brings a field **To reach** (optional) under it, for the number that its latest value counts toward. It takes a number that the Tracker takes. A target that has passed is allowed, and the line under it says so: "Saturday, 1 March 2025. That is in the past." While **Create** is off, the bottom left says what is missing: "Still needs a title and a target date." **Edit** opens the same form filled in, with a select for the Life Aspiration. A Goal that moves takes its Projects and Routines along |
| New Project | Title, Target, with the same words about a past one. The Goal is named under the title. **Edit** opens the same form filled in. The Project stays under its Goal |
| New Routine | Title, Goal, and the days it comes on: **Days of the week** or **Every month**. The first has seven toggles of 46 × 28. The second has the days 1 to 31 as the same toggles, seven in a row, of which one is on, and day 1 at first. The line under them says what a short month does: "every month on day 30, or its last day", and for 31 "every month on its last day". No day of the week is chosen at first: "Choose the days it comes on your list by itself. With none, you add it with “Add today”." The Goal is a select of "No Goal", the active Goals, and the ones not started, with the Goal it was opened for. With none: "Optional. Without one, it is under Upkeep, such as a chore." From **Make it a Routine** in New Action it opens with a title and days filled in, and closes without a question while they are unchanged, because the text is still there. **Edit** opens the same form filled in. The Goal of a Routine stays, so it is named above the title in place of the select |

### 9.7 Trackers

![Trackers](design/trackers.png)

Opens from **Edit Trackers** in the End of day panel, and by clicking a Tracker's name in Week. The Cycles tab is current.

**This DuoCycle**, "average of each week", comes first, a table with 32 high rows. It has one row per Tracker with a value in it, archived ones last, and one column for each of the eight weeks, under its Monday. This week is bold. A cell is the week's average with the decimal places of the Tracker, or its yes days, "3 of 5". A week with no value, and one to come, is empty. The unit is beside the name. With no DuoCycle it is **The last eight weeks**. Figures and no bars: the weeks of one Tracker are too close for bars to tell apart.

**Earlier and later.** Once a DuoCycle is over, the heading has "Earlier DuoCycle" and "Later DuoCycle" at its right end, 26 square. One that is over is "DuoCycle of 7 Sep – 1 Nov" with all its weeks, or "Nothing recorded in these weeks." The last step forward is the present, and the button is then disabled, as is the other one at the first DuoCycle.

Active Trackers are 48 high with up and down buttons, name, kind, unit, **Rename**, and **Archive**. Rename turns the name into a field with **Save** and **Cancel**. Archived ones follow with **Restore**.

The side panel makes a new one. Unit and Decimals show only for Number. With eight active, the form is replaced by "Eight is the most at once. Archive one to add another." **Restore** is disabled too. With none, the list reads "No Trackers yet. Add the first at the right."

### 9.8 Knowledge: Topics

![Topics](design/knowledge-topics.png)

Every Knowledge screen starts with a 58 high bar. It has the tabs Topics, NeuroBits, People, and Remembrance, each with a count, then the search field (section 9.13) and a way to add at the right.

**List, x 0 to 680.** Rows are 48 high with the title, description, and counts of NeuroBits, People, interactions, and open Actions. A zero is blank. Three groups, each sorted by title:

1. **Feeding a Goal**: linked to an active Goal.
2. **Open Actions only**.
3. **Resting**: no Goal or open Action uses these.

**Goals, x 790 to 1152.** In the order of Week. Every active Goal with a Topic, as an 84 high card with "6 NeuroBits, 2 people, 1 interaction to draw on". Count each item once, even when two Topics share it. Below, each Goal that is active or not started and has no Topic gets a dry card with **Choose Topics**.

**Curves.** One per Topic and Goal. The Topic's dot takes the hue of its Goal's aspiration. If its Goals belong to different aspirations, the dot is `none` and each curve keeps its own hue.

**Footer.** "Viewing now", with up to three Media, then "3 more planned", which opens NeuroBits and is left out at zero. "Nothing in progress." when empty.

**New Topic** is a field. Enter opens the Topic dialog with the title filled in, a description field, and **Create**. A taken name says "Another Topic is named Running."

**Empty.** "No Topics yet" and "Topics gather what you know, so it comes back when a Goal needs it."

### 9.9 Knowledge: a Topic

![A Topic](design/knowledge-topic.png)

**Header.** Back, the title, the description, and **Edit**, which opens the Topic dialog with **Save**.

**Left, x 0 to 470, "What you know".** Media, Notes, Documents, People, and interactions, in 32 high rows. At the right of a row is the rating, or the stage, or the link's site. A person shows "Last spoke 19 Jan". An interaction shows its first line, with "Priya Nair, 28 Jan" at the right, newest first, and opens its Person.

**Middle.** The Topic, 148 × 68, with a 2 point outline.

**Right, x 790 to 1152, "What it serves".** Goals as cards, open Actions with working checkboxes, and Actions done in the last 30 days. Done Actions have no curve.

A section shows eight rows, then "4 more", which expands it in place. When nothing uses the Topic, a dry card reads "Nothing uses this yet" with **Link a Goal**.

![A Topic nothing uses](design/topic-resting.png)

### 9.10 Knowledge: NeuroBits

![NeuroBits](design/knowledge-bits.png)

A filter of All, Media, Notes, and Documents. Media sits in three columns, Plan, Viewing, and Completed, with a 3 point rule under each heading in `line`, `text`, and `done`. Notes and Documents are 32 high rows in two columns below. Filtered to one kind, they become cards that also show the text and the link. Lists sort by title.

**Side panel, 366 wide.** The selected item: kind and stage, title, stage buttons, rating, text, link, Topics, Notable, **Used in**, and the Goals its Topics feed. The first item is selected when the screen opens, and stays selected when a change puts another first. A filter that leaves it out selects its own first item. A new item, or one opened from elsewhere, that the filter leaves out sets the filter back to All. **Edit** at the top right opens the form with the kind fixed.

| Stage | Buttons |
|---|---|
| Plan | Start, Complete |
| Viewing | Complete |
| Completed | Rewatch, which clears the rating |

**Used in** lists the open Actions that put the NeuroBit to use, with working checkboxes, then the ones done in the last 30 days. "No Action lately." when there are none. A dropped Action is not in it. **Add an Action** opens Day, on today, with the NeuroBit in New Action and its title filled in to change. What is already typed there stays. Return adds the Action, and ⌘Z drops it, as with any new Action.

Empty columns read "Nothing planned", "Nothing in progress", and "Nothing finished yet". A filter with nothing in it says so in the panel, such as "No Notes yet."

With no NeuroBit at all, the screen is the centered empty state of section 8: "No NeuroBits yet", "A NeuroBit is something you watch, read, or write down.", and **New NeuroBit**.

**New NeuroBit.** 560 wide. Kind, Title, Link, Topics, and Text. Link shows for Media or a Document. The hints in Title and Text are for the kind:

| Kind | Title | Text |
|---|---|---|
| Media | "A book, a course, a podcast…" | "Why it is on your list, and who told you about it" |
| Note | "What you worked out, in a few words" | "In your own words" |
| Document | "A guide, a contract, a plan…" | "What it is for" |

![New NeuroBit](design/bitnew.png)

The picture is from before Media had a text.

### 9.11 Knowledge: People

![People](design/knowledge-people.png)

One row of 66 per person, with the one you have not spoken to for the longest at the top. People with no interactions come first. The chart covers the last 84 days: a dot per conversation, solid between them, and dotted from the last one to today. When the last was more than 20 days ago, the gap is labeled "8 weeks ago".

If the last conversation is older than the chart, the whole line is dotted with "5 months ago". If older ones exist, the solid line starts at the left edge.

**Side panel.** Name, note, Topics, Notable, Actions, and interactions, newest first. **Actions** has the open ones about the person, with working checkboxes, then the ones done in the last 30 days, as **Used in** does for a NeuroBit. **Add an Action** opens Day, on today, with the person in New Action. The first person is selected when the screen opens, and stays selected when a new interaction moves them down the list. Adding an interaction takes the date, today by default, and a note that may be empty. The field grows with the note, also while editing one. Return saves, and Option-Return starts a new line. Once something is typed, the Topic picker and **Add** show under the field. The Topics are what you talked about, and the row shows them under the note. Click the date to change it. Click an interaction to edit its date, note, and Topics in place, with **Save** and **Cancel**. An interaction cannot be deleted.

**Edit** and **New person** open a dialog with Name, Note, and Topics.

### 9.12 Knowledge: Remembrance

![Remembrance](design/knowledge-remember.png)

Previous and next year replace the add field. Next is disabled at the current year. The 84 high strip has the number of Notables and a mark on the year for each.

Each Notable has its day, then its note as the headline, then its kind and title. Without a note, the title is the headline and the button is **Add note**. **Edit note** turns the headline into a field. **Unmark** takes the item out at once, and "Unmarked. Undo" takes its place for five seconds.

The side panel counts Notables by kind and links to the annual review. Clicking a title opens the item.

**Empty.** "Nothing marked Notable in 2026."

**Mark notable.** A 480 wide dialog with one optional line of at most 200 characters.

![Mark notable](design/notable.png)

### 9.13 Knowledge: Search

For what you half remember. The build plan had left search out. There is no picture.

**Field.** 120 to 240 wide and 36 high, with "Search", between the tabs and the way to add. ⌘F puts the cursor in it from any screen. While something is typed, what was found takes the place of the screen below. Return opens the first one, and waits for it when the answer is not there yet. Escape, or going anywhere, ends the search.

**One search.** The server searches, so the app, `lifeos search`, and Raycast find the same in the same order. It reads every text for each search. That takes about 8 ms over ten months of a crowded life and 50 ms over ten years, so there is no index to keep.

**What it looks in.** The titles and texts of Topics and NeuroBits, the links of NeuroBits, the names and notes of People, the titles of Life Aspirations and why they matter, the titles of Goals and Projects, the titles and notes of Actions of any day, interactions, reflections, the notes of weekly reviews and of DuoCycle reviews, and the highlights, lessons, and focus of annual reviews. Every word has to be there, in any order, also inside a longer word. Case and accents do not matter. A name alone finds the Person, and not all of their interactions. In the same way, the title of a Routine finds only its latest Action, and not one for each day. A word of its own note finds any of them. A Routine that has brought no Action yet, a Tracker, a DuoCycle priority, the Pillars and Purpose, and the Guiding Principles are not found. The words "reflection" and "review" find only texts that have them.

**What was found.** "Found 3", then rows with the icon, the title, what it is, and one line of its text from just before the first match. Those with every word in the title come first, then by kind:

1. Topics, NeuroBits, and People, by title.
2. Life Aspirations, then Goals, then Projects, by title, each with the inactive, completed, and dropped ones last. The row says "Life Aspiration" or "Life Aspiration, inactive", "Goal, active", or "Project, on hold". It opens the page of the Life Aspiration, with the Goal or the Project selected and scrolled into sight. They come before Actions, because there are few of them and an Action often repeats a word of its Project.
3. Open Actions, the earliest Do Date first, then done and dropped ones, the latest first. The row says "Action, 29 Jan", "Action, waiting since 20 Jan", "Action, done 6 Jan", or "Action, dropped 6 Jan". It opens the day that lists the Action, with the Action selected. For one in the Backlog, or one that waits, that is today.
4. Interactions, the latest first. The row has the Person's name and "Interaction, 28 Jan", and opens the Person.
5. Reflections, weekly reviews, DuoCycle reviews, and annual reviews, the latest first. The row says "Reflection" and "17 Jan", "Weekly review" and "Week of 11 Jan", "DuoCycle review" and "From 7 Sep", or "Annual review" and "2026". It opens the day with End of day open, the week with its review open, DuoCycle with the menu of that one open, or the annual review.

These are private texts, and `lifeos search` shows lines of them too. So the README leaves it out of what an AI agent may run without asking, and `--kind` keeps it to the kinds that are needed.

One letter finds nearly everything, so only the first 200 show, and the count is of all. Below them it says "These are the first 200. Another word finds fewer."

**Empty.** "Nothing has all of these words." If the search fails, the reason takes its place.

## 10. Behavior on every screen

**Saving.** Checkboxes, stars, status buttons, Topics, and Tracker values save at once. Forms save on their button or Enter. Free text saves as described on its screen. While saving, show the new state with "Saving…". If it fails, go back to the old state and say why.

**Typed text.** Nothing typed is lost without a word.

- The title and time in the Action menu save with any other change there, when the menu closes, and on quitting. ⌘Z takes them back. If the save fails, the text stays in the menu.
- The reflection, the weekly notes, the annual review, and Tracker numbers save on every way out: leaving the field, another screen, the end of the day, and quitting. If the save fails, the text stays with its day, week, or year. When the server was away, the app saves it once it is back.
- "Not saved yet" is only for a reflection, notes, or a review that a person has to know about: a save of it failed, someone else changed it, or the server is unreachable. It stays until the text is saved, also while you type on. Typing alone shows nothing, because every way out saves, and a warning there would be about a loss that cannot happen.
- ⌘S saves all of these at once, and the text in the Action menu, and closes nothing. Nobody needs it, but people press it out of habit, and "Saved" is the answer they want. In a form it does nothing, because only the button of the form saves.
- Text that only a button or Enter saves, such as a new Topic or an interaction, is still there after a visit to another screen.
- Quitting, or closing the window, saves first. If something is left that cannot be saved, such as an open form, a message lists it: "Some text is not saved", with **Go back** and **Quit without saving**.

**Two windows.** If the server says a record changed, keep what was typed, and show the "changed elsewhere" bar with **Reload**. Typed text never replaces what the other window wrote. **Reload** takes the other text where the two conflict, and keeps the rest.

**Offline.** The client already pings every second. Show the bar after three failed pings, so a blip does not flash. Remove it when a ping succeeds, and reload the current screen. While it shows, disable everything that saves. Drop the current "Connected to server" status line.

**Keyboard.**

| Key | Action |
|---|---|
| Tab, Shift+Tab | Move in reading order: navigation, header, content, footer. In Day, the Action list is one stop. Under a menu, dialog, or panel, Tab stays inside it. It also leaves a text area, where Option+Tab types a tab |
| Up, Down | Move the selection in a list. In Day, the list takes the keyboard |
| ⇧Up, ⇧Down | Select one more Action in Day, or one fewer |
| Space | Complete, reopen, or restore the selected Action, or press the focused button. With several selected, complete them |
| Enter | Submit a form, or open the menu of the selected Action. With several selected, open **Move to…** |
| Delete | Drop the selected Actions |
| ⌘Z | Take back typing, then the last change to an Action, to several at once, or to a Tracker value, or the last drop of a Goal, Project, or Routine, the change of a Life Aspiration to inactive or active, or the removal of a DuoCycle |
| Escape | Close the menu, dialog, or drawer, then clear the selection, then leave the field, then zen mode. A form with something typed asks first |
| ⌘Enter | **Done** in End of day, also from the reflection. Nothing while a menu, a form, or the palette is open over it |
| ⌘S | Save what is typed, and stay there |
| ⌘D | Discard the form, when it asks |
| ⌘1 to ⌘4 | The four zones |
| ⌘N | Focus the New Action field in Day, from any screen. The day is the one that **Add an Action** would plan for (section 9.1) |
| ⌘F | Search, from any screen |
| ⇧⌘P | Open the command palette, from any screen, and close it again |
| ⌘⇧L | Switch between dark and light. The choice is remembered |
| ⌘+, ⌘−, ⌘0 | Zoom in, zoom out, and the actual size (section 6). ⌘= zooms in too |

**Command palette.** It lists what can be done now, and leaves out a command that has nothing to act on.

- Before anything is typed, no row is highlighted, so Enter does nothing. Down goes to the first.
- Every typed word has to start a word of the title, or one of the other words that the command is found by, such as "book" for **New NeuroBit**. Case and accents do not matter, and "a", "an", and "the" before another word are skipped. Whole words of the title come first, then the start of its words, then the other words. When nothing matches, first letters do, so "na" finds New Action.
- Goals and open Actions whose title fits what is typed come after every command, so none of them takes the place of a command. Here every typed word has to start a word of the title, and first letters alone find nothing. The better fits come first, then Goals to work on, Actions by Do Date, and Goals that are over. A missed Action that no list shows is left out, and so is what a Routine will bring.
- Enter on one of them changes nothing. It goes to the page of the Goal's Life Aspiration, or to the day that lists the Action, and selects it there. The next ⇧⌘P then starts with its commands. So completing or dropping it takes a second palette, which names it first.
- The last row searches for what is typed.
- With Actions selected in Day, their commands come first before anything is typed, and after every other match once something is. So Enter on "today" opens today, and moves nothing.
- A Goal that you went to or chose on the page of its Life Aspiration has **Activate**, **Complete**, and **Drop**, as its buttons there, in the same place as the commands for Actions. The Goal that the page shows before you choose one has none.
- A command that ends in "…" asks for one more thing: a Goal, a Life Aspiration, a Person, a priority, a Project, a date, or a backup. **Extensions…** opens a form instead. Escape goes back to the commands, and out the second time. A question with nothing to choose from has no command.
- A date shows as it was read before Enter. **Go to a date…** reads it as **Go to** does, with the last such day first and the next one after it. Moving takes the coming one.
- **Set project…** is for one Action that no Routine brought. It lists the active Projects, each with its Goal at the right, so the name of the Goal finds them too. **No project** comes first. The Project that the Action has now is left out, as **Set priority…** leaves out its priority.
- **Move all still open…** is there while **End of day** is open, for what the panel says is still open. As the button of the panel does, it also works on a past day. It asks for a date, and shows how much is planned on that day before Enter, so that nobody fills tomorrow without seeing it. The panel stays open, and ⌘Z takes the move back there.
- **Back up now** and **Restore a backup…** show only in an installed LifeOS. The menu bar program does both, so they work while the server is away. **Restore a backup…** comes after every other command. It lists the backups as "Fri 26 Dec, 09:12", the newest first, and "yesterday" and "december" find them too. The app looks them up only then, so opening the palette never waits for them.
- The menu bar program asks before a restore, on top of the app and with the keyboard. The app has no question of its own, and says nothing after **Cancel**. For the restore it quits as with ⌘Q, which saves what is typed, and opens again after it.
- What applies to an Action is as in its menu (section 9.1). On a past day, it can only be completed, reopened, or restored. Several can be completed, moved, and dropped.
- It closes an open menu, which saves its text, and a form with nothing typed. A form with something typed asks first. **End of day** and the weekly review stay open under it.
- When it closes, the keyboard is back where it was, with the same text selected. Only then does the command run.
- ⌘Z takes back typing in its field, and never a change behind it.

**Where the cursor starts.** In the first field of a form. **Add one** and **Add an Action** put it in New Action, **End of day** in the reflection, **Open review** in the weekly notes, and **Add Pillar** in the new Pillar. After the Action menu or a dialog closes in Day, the keyboard is back on the selected Action. If that Action has left the list, the one that took its place is selected.

**Screen readers.** Every control needs a name with its object, such as "Complete Morning run". Keep the names the client uses today where the control still exists, because the end-to-end scenarios find widgets by name. Lines are invisible to a screen reader, so put their meaning into the row's name: "Fix the sign-up email, P1, serves Open Fieldnote to customers".

**Long lists.** Fixed-height rows draw only what is visible. Skip any curve whose row is off screen.

## 11. Data the design needs

Most of the design uses data the client already has. These reads are new. Editing a Topic and editing a NeuroBit already have server calls (`UpdateTopic`, `SaveNeuroBit`) but no form in the client.

| Read | Used by |
|---|---|
| The Goal and Life Aspiration of each Action | Day, Week |
| Actions planned after today, with their Goal and Project | Day (coming days), Week, DuoCycle, Life Aspiration |
| Actions of a past day, done and not done | Day (past days), Week |
| Completed Actions per Goal per day, for a week | Day (squares), Week |
| Completed Actions per Goal per week, for a DuoCycle | DuoCycle |
| All Goals of all Life Aspirations | Year, Overview |
| The next Actions of a Project, by title and date | Life Aspiration |
| Every Action of one Project | Life Aspiration, when the list opens |
| The number of things to fix per Life Aspiration | Tabs, Overview, DuoCycle |
| Every Tracker over each week of the DuoCycle, or of one that is over | Trackers |
| The active Goals of every Topic, in one read | Topics, NeuroBit panel |
| Interactions of every Person in the last 84 days | People |
| The last done Action of each Project and Routine, however long ago | Day (cards), Life Aspiration |
| Every Tracker over the four weeks up to a day, and its latest value however long ago | Day (cards), DuoCycle, Life Aspiration |
| The title and kind of every NeuroBit, without its text | Day (rows, Action menu, New Action) |
| The name of every Person | Day (rows, Action menu, New Action) |

An Action has one new stored text, its note, and two new stored days, since when it waits and its deadline. A Goal has one new stored number, the one to reach, and one new stored day, the one it was dropped on. Four links are new stored fields: the Tracker that a Goal names, the NeuroBit that an Action puts to use, the Person that an Action is about, and the Topics of an interaction. "Things to fix" is computed on read: a Life Aspiration with no active Goal, an active Project with no open Action, and an active Goal with no planned Action.

## 12. Decided against

Seven directions and five styles were prototyped. "Owner" marks the owner's own words or choice. The other reasons are the designer's.

### Layouts

| Direction | What it was | Why not |
|---|---|---|
| Workbench | List, table, and inspector panel | Owner liked its Focus Zone. The Day list keeps its dense rows and its grouping. The inspector went, because lines now show what an Action is for |
| Daybook | A quiet diary page | Not picked. It gave each Action the most room and showed the least at once |
| Long view | Timelines for every screen | Owner liked its Life Aspiration and Cycles screens. Its Focus Zone in lanes gave up the priority order |
| Combined | Workbench's Day with Long view's timelines | Replaced. It joined screens, not ideas |
| One timeline | Everything on one calendar with days left | Owner liked that it "makes you focus on how much time is left". Kept as the time strip and the calendars |
| Line of sight | Curves from Action to Goal to aspiration | Owner liked that it shows what helps a Goal and what is left out. Kept as the lines. Grouping the day by Goal was dropped, because it hid the priority order |
| Poster | One huge Action at a time | Not picked. It hides the rest of the day |

Lifelines joins One timeline and Line of sight, which is what the owner asked for.

### Styles

| Style | Why not |
|---|---|
| Transit | Thick lines and solid signs like a metro map. Strong at a distance, loud with many Goals |
| Soft | White rounded cards. Pale fills made the Goals stand out less, and its shadows cost more to draw |
| Planner | Paper, serif type, and highlighter. Its wider letters cut off more titles |
| Instrument | Hairlines and fixed-width numbers. Dense and precise, but cold for a life-planning app |

The owner chose Signal.

### Smaller decisions

| Not done | Why |
|---|---|
| One layout for Day, Week, DuoCycle, and Year | Owner asked for views with only the information that matters for each |
| Letting people choose between two calendar views | Owner preferred one combined view |
| A color per Goal | Goals come and go, so colors would keep changing meaning. Aspirations last |
| A color picker for Life Aspirations | It needs a new field and lets people pick hues that clash with `attention` and `error` |
| A completion date on completed Goals | The app does not store one |
| "Overdue" warnings for People | People have no contact schedule, so the chart shows the gap and does not judge it |
| Reflections on the Week grid | They pushed the Goals off the screen. They are in the review drawer |
| ⌘P to open any record by its name | ⌘F finds nearly every record from any screen, and Enter opens the first. Section 9.13 has what it looks in. At first the command palette had no records either, for the same reason. Three simulated users typed the name of a Goal or an Action there all the same, so since 2026-12-26 it has those two, under every command. The others stay with ⌘F, because more rows make the wrong one easier to run |
| **Undo** in the command palette | ⌘Z is shorter. It would be unclear whether it takes back typing or a change |
| Matching loose letters in order, as other palettes do | In a try of 41 queries it put the wanted command first in 28, and whole words did in 41 |
| Recently used commands first in the palette | Two or three letters may be enough. Use it for some weeks first |
| Extensions from other people | They would need a stable interface and a limit on what they read, and LifeOS holds private texts. `lifeos` and Raycast are there for your own scripts |
| Showing the server version | It means nothing to the person using it. Only trouble is shown |
| A 720 × 520 minimum window | Seven days with titles do not fit |

## 13. Settled while writing

These were decided to complete this document. The owner has not reviewed them one by one. Changing any of them does not affect the rest.

- **Screens and forms drawn after the last review:** Alignment overview, Action menu, End of day panel, weekly review drawer, DuoCycle form, no DuoCycle, Trackers, annual review, New NeuroBit, New Goal, Mark notable, the empty, loading, failed, and offline states, and the two component boards.
- **Additions to approved screens:** the ⋯ button on a selected Action, previous and next week and year, the Year header, **Open review** in the Week footer, the Overview tab, and a **New NeuroBit** button instead of a field.
- **Described but never drawn:** the Purpose and Pillars, Guiding Principles, Project, Routine, Topic, and Person dialogs, hues 5 to 8, weeks and years other than the current one, late targets, a saved DuoCycle that has not begun, and windows larger than 1200 × 780.
- **Dark is the default theme.** The owner was asked twice and has not answered, so this is an assumption.
- **Rules without a source:** the keyboard shortcuts, the steps and limits of zoom, the 960 × 600 minimum window and what gives way in it, the look of the seven days on a Goal card, that a disabled button is not a paler one, motion timings, three failed pings, five-second undo, what ⌘Z covers and where it ends, where a dropped Action shows, the order of Today and Backlog, that a past day keeps what is moved or done later, three-second "Saved", the next step of a Goal and the day it plans for, that a coming week keeps this week's review, the question before a form is discarded, when a Tracker number looks like a slip, that an Action keeps its NeuroBit when dropped, what search looks in and its order, and "show N, then more" limits.

One known flaw: in Week, a title over about 20 characters in a 150 wide column is cut off with "…". "Clean the kitchen shelves" shows it.

## 14. Building it in egui

Checked in the source of egui and epaint 0.38.1. **The drawing speed of these screens has not been measured.** Measure Week and Life Aspiration first, against the frame-time gates in [`plan.md`](archive/plan.md).

| Need | In egui |
|---|---|
| Font weights from one file | Set the `wght` axis in the `coords` of a `TextFormat` |
| Letter spacing | `extra_letter_spacing` in `TextFormat` |
| Curves | A cubic Bézier shape |
| Dotted straight lines | `Shape::dashed_line` |
| Dashed rounded outlines | Not built in. Draw four dashed lines and four short corner arcs, or plain corners |
| Dialogs and menus | `Modal` and `Popup` |
| Blurred backdrop | Not possible, and not used |
| Real italics | Not available, and not used |

Things that cost the most:

1. **Life Aspiration.** A tree joined to two time scales, all hand painted.
2. **Week.** Row heights depend on the busiest day, so measure before painting.
3. **DuoCycle and the Topic page.** Hand painted, with labels that must not collide.
4. **Day.** The curves must follow the rows as the list scrolls.

Put positions in plain functions that take data and return shapes and label boxes, with no egui calls. Then the collision, column width, and date rules in this document can be unit tested without a window.

A build order in which each step can ship:

1. Tokens, fonts, icons, the shared components, the window size, and the navigation. Every screenshot test needs new images here.
2. The time strip and Day.
3. Week and the weekly review drawer.
4. DuoCycle and its form.
5. The Alignment Zone.
6. Year, annual review, and Trackers.
7. Knowledge.
