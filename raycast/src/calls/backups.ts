import { z } from "zod";
import { only, type Run } from "../cli.ts";

/** `lifeos` waits 1 minute for a backup, after a look at the list. */
const CREATE_TIMEOUT_MS = 70_000;
/** `lifeos` waits 10 minutes for the answer on the screen and the restore. */
const RESTORE_TIMEOUT_MS = 11 * 60_000;

const backup = z.object({
  id: z.string(),
  made_at: z.iso.datetime({ offset: true }),
  /** `daily`, `manual`, `before-restore`, or `before-` and a version. */
  reason: z.string(),
});
export type Backup = z.infer<typeof backup>;

export function backupCalls(run: Run) {
  return {
    /** The newest first. */
    backups: () => run(only("backups", z.array(backup)), ["backup", "list"]),
    backUp: () => run(only("backup", backup), ["backup", "create"], { timeout: CREATE_TIMEOUT_MS }),
    /**
     * LifeOS asks on the screen first, and this waits for that and for the
     * restore. Answers how it was before. When `lifeos` ends sooner, the restore
     * goes on, and the menu bar icon says how it ended.
     */
    restoreBackup: (id: string) =>
      run(only("before_restore", backup), ["backup", "restore", id], {
        timeout: RESTORE_TIMEOUT_MS,
        endsWithCommand: true,
      }),
  };
}
