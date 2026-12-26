# Knowledge

Topics, NeuroBits, People, interactions, and Notables. Add `--prod --json` to each command. [SKILL.md](../SKILL.md) has the rules for all of them.

| Command | Does |
| --- | --- |
| `lifeos search '<words>'` | Finds Topics, NeuroBits, People, Life Aspirations, Goals, Projects, Actions, interactions, reflections, and reviews with every word in the title or the text. `--kind` keeps it to one kind, and can be repeated |
| `lifeos topic list` | Lists every Topic with its id, and how many Goals, Actions, NeuroBits, and People link to it |
| `lifeos topic show <id>` | Shows a Topic and everything that links to it |
| `lifeos topic create '<title>'` | Creates a Topic. `--description '<text>'` |
| `lifeos topic edit <id>` | Changes its `--title` or `--description` |
| `lifeos action topics <id>` | Changes the Topics of an Action, with the Topic flags below |
| `lifeos goal topics <id>` | Changes the Topics of a Goal, with the Topic flags below |
| `lifeos neurobit list` | Lists the NeuroBits. `--kind <media, note, document>`, and for Media `--stage <plan, viewing, completed>` |
| `lifeos neurobit show <id>` | Shows a NeuroBit with its text, the `body` |
| `lifeos neurobit create '<title>' --kind <kind>` | Creates a NeuroBit. `--url <url>`, `--body '<text>'`, `--topic <id>`, and for Media `--stage <plan, viewing, completed>` and, when completed, `--rating <1-5>` |
| `lifeos neurobit edit <id>` | Changes its `--title`, `--url` or `--no-url`, `--body`, or Topics. Its kind never changes |
| `lifeos neurobit stage <id> <viewing, completed>` | Moves Media to another stage |
| `lifeos neurobit rate <id> <1-5>` | Rates completed Media. `--no-rating` in place of the number clears the rating |
| `lifeos person list` | Lists the People, with the day of the last interaction |
| `lifeos person show <id>` | Shows a Person with their note and every interaction |
| `lifeos person create '<name>'` | Creates a Person. `--note '<text>'`, `--topic <id>` |
| `lifeos person edit <id>` | Changes their `--name`, `--note`, or Topics |
| `lifeos interaction list` | Lists the interactions with everyone in the last 30 days, with their notes. `--from <date>` goes back further |
| `lifeos interaction add <person-id>` | Adds one of today. `--on <date>`, `--note '<text>'`, `--topic <id>` |
| `lifeos interaction edit <id>` | Changes its `--on`, `--note`, or Topics. Its Person never changes |
| `lifeos notable list` | Lists every Notable. `--year <year>` lists one year |
| `lifeos notable mark <kind> <id>` | Marks something Notable today. The kind is `action`, `goal`, `project`, `neurobit`, or `person`. `--note '<text>'` says why, in one line of up to 200 characters |
| `lifeos notable edit <id> --note '<text>'` | Replaces the note of a mark |
| `lifeos notable unmark <id>` | Removes a mark and its note. The item stays |

**Topic flags.** An edit takes `--add-topic <id>` and `--remove-topic <id>`, which keep the other Topics. `--topic <id>` replaces them all, and `--no-topics` unlinks them all. All but `--no-topics` can be repeated. Nothing links to more than 5 Topics.

**Long texts.** A description, a body, or a note of a Person or an interaction can also come from a file, as in `--body-file <path>`, or `-` for stdin. In an edit, `--append` adds the text as a paragraph after what is there.

## Answers

`create`, `edit`, `stage`, and `rate` print the thing as it is now, as `show` does. A `neurobit`:

```json
{
  "schema_version": 1,
  "neurobit": {
    "id": "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71",
    "title": "Why We Sleep",
    "kind": "media",
    "stage": "completed",
    "rating": 4,
    "url": null,
    "body": "Priya suggested it.",
    "topics": [{ "id": "0198b1c2-1111-7a10-9c44-5a1f0e6b2d71", "title": "Sleep" }],
    "version": 3
  }
}
```

- `search` prints `hits`, those with the words in the title first, and `total`. With more than 200, `hits` has the first 200, so add a word. Each has `kind` (`topic`, `neurobit`, `person`, `aspiration`, `goal`, `project`, `action`, `interaction`, `reflection`, `weekly-review`, `duo-cycle-review`, or `annual-review`), `id`, `title`, and `excerpt`, a line of the text. Run `show` for the whole text of a Topic, a NeuroBit, or a Person.
  - An aspiration, a goal, and a project have `status`, in the words of `aspiration status`, `goal status`, and `project status`. A project also has `goal_id`. The ones that are inactive, completed, or dropped come last of their kind. Run `show` for the rest.
  - An action has `action`, with its `state`, `do_date`, `waiting_since`, `completed_on`, and `dropped_on`. Open ones come first. The title of a Routine finds only its latest Action.
  - An interaction has the Person's name as its `title`, and also `person_id` and `on`. `person show <person_id>` has the whole note.
  - The `id` of a reflection is its day, of a weekly review its Monday, of a DuoCycle review its first Monday, and of an annual review its year. `day show <id>`, `weekly-review show --week <id>`, `duo-cycle review show --on <id>`, and `annual-review show <id>` have the whole text.
- `topic show` prints `topic`, `goals`, `open_actions`, `recent_done` (the last 30 days), `neurobits`, `people`, and `interactions`, which have no notes there.
- `person show` prints `person`, with `name`, `note`, `topics`, and `version`, and `interactions`, newest first. After a change there are no `interactions`.
- `action topics` and `goal topics` print the changed `action` or `goal`, with its `topic_ids`.
- An interaction has `person`, whose `title` is the Person's name, `on`, `note`, and `topics`.
- A Notable has `item`, with its `kind`, `id`, and `title`, and `marked_on` and `note`. Its own `id` is for `edit` and `unmark`.
- `notable unmark` prints what it removed as `unmarked`. `null` means that no mark has that id, and nothing changed. The id of the item is not the id of the mark.
- `list` leaves out descriptions, bodies, and the notes of People.

## Rules

- When the user half remembers something, use `search` with one or two words of it. Give `--kind` when you know what it was. It does not look through Routines and Trackers, but the title of a Routine finds its latest Action.
- People, interactions, and notes are private. Read them only when the request needs them, and do not copy them into other tools or files. `person list` is enough to find an id. `search` without `--kind` also shows lines of them, and of reflections and reviews. Search those only when the user asks for what they wrote.
- Ask before you remove a Notable mark. Its note goes with it, and marking the item again puts it on the new day.
- Ask before you replace a text that the user wrote. To add to it, use `--append`.
- To rewrite a NeuroBit's or a Person's text, read it with `show`, and save it with `--if-version` and that `version`. Topics and interactions have no version, so read them right before you edit.
- Look in `topic list` before you create a Topic. Two cannot have the same title. Two People can share a name, so ask which one the user means.
- An article, a book, or a video is `media`, also one to read or watch later. New Media is in the stage `plan`, unless `--stage` says otherwise.
- Media goes to `viewing` or `completed`, and from `completed` back to `viewing`, which clears its rating. Tell the user so first. Nothing goes back to `plan`.
- When an `--append` exits 3, it may have landed. Read the thing before you run it again, or the paragraph is there twice.
- `lifeos` cannot delete a Topic, a NeuroBit, a Person, or an interaction. Say so.

## Examples

"I finished Why We Sleep, four stars." Run `lifeos neurobit list --kind media --prod --json`, find its id, and run `lifeos neurobit stage <id> completed --prod --json` and then `lifeos neurobit rate <id> 4 --prod --json`. If it is not there, run `lifeos neurobit create 'Why We Sleep' --kind media --stage completed --rating 4 --prod --json`.

"I had coffee with Ana." Run `lifeos person list --prod --json`, find their id, and run `lifeos interaction add <id> --note 'Had coffee' --prod --json`.
