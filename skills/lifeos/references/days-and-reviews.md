# Days and reviews

Add `--prod --json` to each command. [SKILL.md](../SKILL.md) has the rules for all of them.

| Command | Does |
| --- | --- |
| `lifeos day show` | Shows today's Success Actions and reflection. A date after it shows that day |
| `lifeos day star <action-id>` | Makes an Action of today a Success Action. A day has up to 3 |
| `lifeos day unstar <action-id>` | Takes the star away |
| `lifeos day reflect --append --reflection '<text>'` | Adds a paragraph to today's reflection |
| `lifeos day reflect --if-version <n> --reflection '<text>'` | Replaces today's reflection |

`star`, `unstar`, and `reflect` take `--on <date>` for another day. For a text of several lines, use `--reflection-file <path>`, or `--reflection-file -` for stdin.

## Answers

Every `day` command prints the day as it is now:

```json
{
  "schema_version": 1,
  "day": {
    "date": "2027-01-11",
    "success": [{ "id": "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71", "title": "Fix the sign-up email" }],
    "reflection": "Slept well.",
    "version": 3
  }
}
```

## Rules

- A star needs an Action that is on that day. For one on another day, move the Action first, or star it with `--on`.
- When the user tells you about their day, use `--append`. Write what they said, in their words.
- To rewrite a reflection, read it with `day show`, and show the user the new text before you save it with `--if-version` and that `version`.
- When a `reflect --append` exits 3, it may have landed. Read the day before you run it again, or the paragraph is there twice.
