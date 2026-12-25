# Backups

Add `--prod --json` to each command. [SKILL.md](../SKILL.md) has the rules for all of them.

A **backup** is a file with everything in LifeOS at one moment. LifeOS makes one each day by itself. The program behind its menu bar icon answers these commands, also when the server does not run. Development has no backups.

| Command | Does |
| --- | --- |
| `lifeos backup list` | Lists every backup, the newest first |
| `lifeos backup create` | Backs up LifeOS now. It takes about a second, and the user can keep working |
| `lifeos backup restore <id>` | Goes back to a backup, after the user says yes on the screen |
| `lifeos backup restore --file <path>` | The same with a file from another place, such as another Mac |

## Restoring

**Restore only when the user asks to go back to a backup.** Everything entered since then leaves LifeOS. To take back one change, use [undo](../SKILL.md#undo) or the command for that thing.

1. Run `list`, and find the backup that fits what the user said. If more than one fits, show them with their times and ask which.
2. Tell the user that LifeOS will ask on the screen, and that **they have to answer there**. No flag answers for them. Never click that question yourself, and do not look for a way around it.
3. Run `restore` with a limit of at least 10 minutes, because it waits for the answer and for the restore. If your shell stops a command sooner, run it in the background.
4. Tell the user which backup LifeOS is back to, and the `id` in `before_restore`. That is how it was until now, so restoring it brings everything back.

- After `cancelled`, stop. The user said no, or was not there. Run it again only when they ask.
- After `refused`, nothing changed. The message says why, such as that another backup runs, or that the file is damaged.
- After `unreachable` with a message about how the restore ended, nobody knows which data is there. Do not run it again. Ask the user to open LifeOS and look.

## Answers

`list` prints this. `reason` is `daily`, `manual`, `before-restore`, or `before-` and the version that was installed next. `made_at` has the local time of the Mac.

```json
{
  "schema_version": 1,
  "backups": [
    {
      "id": "20261226-091200-daily",
      "made_at": "2026-12-26T09:12:00+01:00",
      "reason": "daily",
      "bytes": 60075
    }
  ]
}
```

`create` prints the new one as `backup`. `restore` prints this. With `--file`, `backup` is `null` and `file` is the whole path.

```json
{
  "schema_version": 1,
  "backup": { "id": "20261226-091200-daily", "made_at": "2026-12-26T09:12:00+01:00", "reason": "daily", "bytes": 60075 },
  "file": null,
  "before_restore": {
    "id": "20261226-154500-before-restore",
    "made_at": "2026-12-26T15:45:00+01:00",
    "reason": "before-restore",
    "bytes": 60100
  }
}
```
