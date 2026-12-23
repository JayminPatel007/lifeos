# Where the Swift app differs from the design

This compares the Swift app in `mac/` with [`design.md`](design.md) and the images in [`design/`](design/), as of 24 December 2026. Most screens match. This lists what does not.

## How it was compared

- **Dark screens.** Every screen the design draws was put side by side with its image. The app showed the same sample life, from `scripts/mac-e2e.sh`.
- **Light screens.** The design has no light screen images, only the two boards of shared parts (`parts-light.png` and `parts2-light.png`). Each light screen was compared with those boards and with its own dark version.
- **Undrawn parts.** The design describes some things without drawing them. A short scenario, since removed, photographed each one against the doc's words.
- **Sample data.** Some differences come from the sample data, not the app: four Trackers instead of eight, and Actions on other days. Those are left out.

## To fix

These are wrong against the design or plainly broken. They are ordered by how often you would see them.

| # | Where | What is wrong | What the design wants |
|---|---|---|---|
| 2 | Day, Action menu | The menu opens to the right of ⋯ and covers the Goal cards | Under the row, with ⋯ near its middle, over the list (`menu.png`) |
| 4 | While loading, or when loading fails | The header says "0 DuoCycles under way" and "Pick a Monday", as if there were none | The header as it will be, or shapes in `raised` where it will be (`loading.png`, `error.png`) |
| 5 | New DuoCycle, start date not a Monday | "Try 8 March" for 2 March, the next Monday | "Try 1 March", the Monday before (section 8, Messages) |
| 6 | Long lists, every screen | Every row is drawn, even off screen. Day takes 0.5 to 0.6 s with 200 Actions | "Fixed-height rows draw only what is visible. Skip any curve whose row is off screen" (section 10) |
| 7 | Alignment Zone tabs, with seven or more Life Aspirations | The tabs run off the right edge. They scroll sideways, but nothing shows there are more, and the "why" text at the right is pushed out | Not drawn. The design has four aspirations |
| 8 | Places with nothing to count | "0 of 0 priorities achieved" in an empty year | Not drawn. Hiding a count of nothing reads better |
| 9 | Year, a past year | "0 days left in 2026" | Not drawn. Something like "2026 is over" fits better |
| 10 | NeuroBits, filtered to one kind | The side panel keeps the item chosen before, even when it is not in the filter, such as a Media item under Notes | The first item of the filter, chosen when the screen opens (section 9.10) |
| 11 | NeuroBits, with none | Empty columns with "Nothing planned" and a sentence in the side panel | Possibly the centered empty state of section 8: title, sentence, and **New NeuroBit** |
| 12 | Hover fades | They play even when macOS asks for reduced motion. The drawer and dialogs already stop | "If the system asks for reduced motion, use none" (section 4) |
| 13 | Life Aspiration, a late Project | Its next Action's title is cut to "Action f…" beside "Due 18 Jan, 10 days late" | Not drawn |

## Where the images and the app disagree on order or words

Here the app follows the doc's text, or adds something small. Each is a choice for you, not a bug.

| Where | Image | App | Why |
|---|---|---|---|
| Week, Year, DuoCycle, and Topics: Goals inside a Life Aspiration | Creation order: Run, then Sleep. In Topics, the order of the Topics that feed them | By target: Sleep, then Run | One order everywhere, so that a Goal is in the same place. In Topics, more curves cross |
| Overview: Pillars | Blocks in `raised` | Plain text | The blocks looked like buttons and could not be pressed |
| Life Aspiration: dots of a Routine with days | In the middle of the row, with **Add today** over them | Along the top of the row, with **Add today** under them | The button covered one of the days |
| Life Aspiration: Projects of a Goal | Creation order | By target, completed ones last | The doc gives no order |
| Topics, the Topic picker, and NeuroBits lists | Not alphabetical | Alphabetical | The doc says "sorted by title" |
| A Topic page: People | Mum, then Lena | Lena, then Mum | Alphabetical. The doc gives no order |
| An Active Routine done today | "Added for today" | "Added for today", then "Done today" once done | Small addition |
| The offline bar | "Trying again every few seconds" | "Trying again every second" | The app pings every second, as section 10 says |
| DuoCycle header | "1 of 3 achieved" | "1 of 3 achieved, Locked since 11 January" | Small addition |
| Life Aspiration footer | No ⋯ | ⋯ before **Add a Goal** | Holds the less used actions |
| NeuroBits side panel | No **Edit** | **Edit** | Section 9.10 asks for it |
| NeuroBits side panel | No **Used in** | **Used in** and **Add an Action** | A Note can say which Action it is for (section 9.10) |
| New NeuroBit: Media | No **Text** | **Text** | For who recommended it, and why |
| Topics: counts | NeuroBits, people, open Actions | Interactions too | An interaction can have Topics |
| Week footer | "Weekly review 2 of 5", **Notes**, "1 Project with no next Action" | The week too, **Open review**, "1 to fix" | The review stays on this week when next week is open, and the count opens a list. The drawer has the count in full |
| Week footer | Step titles wrap on two lines | Some fit on one | Spacing only |
| Goal cards: the seven days | Squares in four shades | A letter over each, the count in a day with done Actions, a ring for a planned one | The shades could not be told apart, and nothing explained them ([design.md](design.md#goal-card)) |
| A button that is off | Its own colors at 45% | `text_3` on `raised` | A primary one could not be read |

## Parts the design describes but never drew

Section 13 lists these. The app builds each one from the doc's words. They work, but nobody has reviewed how they look.

| Part | How the app shows it |
|---|---|
| Purpose and Pillars dialog | Purpose text area, one field per Pillar with ×, **Add Pillar**, and "Two to six work best" |
| Project and Routine dialogs | The Goal with its hue dot, then Title, plus Target for a Project |
| Topic and Person dialogs | Title and description for a Topic. Name, note, and Topics for a person |
| Hues 5 to 8 | Cyan, lime, rose, and tan, with the doc's values. They look right on cards, curves, tabs, and Year ribbons |
| Late targets | "Due 18 Jan, 10 days late" in `attention`, in the Life Aspiration and DuoCycle screens |
| A saved DuoCycle that has not begun, while one runs | "The next DuoCycle starts on Monday, 1 March" in the DuoCycle footer, and a filled slot on Year |
| Other weeks and years | Same layout. A past week shows its done marks and a completed review. A coming year shows its dashed DuoCycle slots |
| Windows over 1200 × 780 | At 1600 × 1000, the Day list and the calendars stretch. The Goal cards keep their width at the right |

The loading and failed screens are drawn in the design, and the app matches them closely, apart from item 4.

## Not checked

- **A saved DuoCycle that has not begun, with none running.** The design gives its title, sentence, and time strip (sections 6 and 9.3). No scenario creates it.
- **Light theme in detail.** Each light screen was compared with the two light boards, not pixel by pixel. The tests check the contrast of its colors.
- **Keyboard and screen reader.** The `keyboard` scenario covers Tab in Day, in its menus, and in some forms. Not walked through: Tab with keyboard navigation on in System Settings, which also stops at buttons, and every control's spoken name.
