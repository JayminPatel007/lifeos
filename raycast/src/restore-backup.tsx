import { setTimeout } from "node:timers/promises";
import { Action, ActionPanel, closeMainWindow, Icon, List, PopToRootType } from "@raycast/api";
import { usePromise } from "@raycast/utils";
import type { Backup } from "./lifeos.ts";
import { Empty, isDevelopment, lifeos, OpenSettings, Reload } from "./screen.tsx";
import { NO_BACKUPS, showEnd } from "./toasts.ts";
import { backupReason, backupTime } from "./words.ts";

/** A refusal comes sooner, and then there is no question on the screen. */
const ASKED_AFTER_MS = 500;

export default function RestoreBackup() {
  return isDevelopment ? <NoBackups /> : <Backups />;
}

function Backups() {
  const { data: backups, isLoading, revalidate } = usePromise(lifeos.backups);

  return (
    <List isLoading={isLoading} searchBarPlaceholder="Search Backups">
      <Empty
        answer={backups}
        words={{
          title: "No backups yet",
          subtitle: "LifeOS makes one each day. Back Up Now makes one at once",
          cannot: "Cannot show the backups",
        }}
        reload={revalidate}
      />
      {backups?.ok &&
        backups.value.map((backup) => (
          <List.Item
            key={backup.id}
            icon={Icon.Clock}
            title={backupTime(backup)}
            subtitle={backupReason(backup)}
            keywords={backupReason(backup).split(" ")}
            actions={
              <ActionPanel>
                <Action
                  title="Restore"
                  icon={Icon.RotateAntiClockwise}
                  onAction={() => restore(backup, revalidate)}
                />
                <Reload reload={revalidate} />
              </ActionPanel>
            }
          />
        ))}
    </List>
  );
}

function NoBackups() {
  const { title, message } = NO_BACKUPS;
  return (
    <List>
      <List.EmptyView
        title={title}
        description={message}
        actions={
          <ActionPanel>
            <OpenSettings />
          </ActionPanel>
        }
      />
    </List>
  );
}

/**
 * LifeOS asks on the screen, so Raycast asks nothing and gets out of the way.
 * It may unload this command before the restore ends. Then `lifeos` ends too,
 * and the menu bar icon says how it went.
 */
async function restore(backup: Backup, reload: () => void) {
  const restoring = lifeos.restoreBackup(backup.id);
  const isAsked = await Promise.race([
    restoring.then(() => false),
    setTimeout(ASKED_AFTER_MS, true),
  ]);
  if (isAsked) await closeMainWindow({ popToRootType: PopToRootType.Suspended });

  const restored = await restoring;
  if (!restored.ok && restored.error.kind === "cancelled") return;
  await showEnd(restored, {
    done: () => ({
      title: `LifeOS is back to ${backupTime(backup)}`,
      message: "How it was before is the newest in Restore Backup",
    }),
    failed: `LifeOS did not go back to ${backupTime(backup)}`,
    noAnswer: "No answer about the restore",
  });
  reload();
}
