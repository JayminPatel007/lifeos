import { openExtensionPreferences, showToast, Toast } from "@raycast/api";
import type { Answer, LifeOs, LifeOsError, OpenAction, Titled } from "./lifeos.ts";

/** Runs one change of an Action, and says in a toast how it went. */
export async function change({
  title,
  run,
  done,
  failed,
  explain = (error) => error.message,
  undo,
}: {
  title: string;
  run: () => Promise<Answer<Titled>>;
  done: string;
  failed: string;
  explain?: (error: LifeOsError) => string;
  undo?: () => void;
}): Promise<Answer<Titled>> {
  const toast = await showToast({ style: Toast.Style.Animated, title });
  const answer = await run();
  if (answer.ok) {
    toast.style = Toast.Style.Success;
    toast.title = done;
    toast.message = answer.value.title;
    if (undo) toast.primaryAction = { title: "Undo", onAction: undo };
  } else {
    toast.style = Toast.Style.Failure;
    toast.title = failed;
    toast.message = explain(answer.error);
    if (answer.error.kind === "cli-not-found") {
      toast.primaryAction = {
        title: "Open Extension Settings",
        onAction: () => void openExtensionPreferences(),
      };
    }
  }
  return answer;
}

/** `reload` runs after a failure too, because the Action may have changed elsewhere. */
export async function complete(lifeos: LifeOs, { id, title }: OpenAction, reload: () => void) {
  await change({
    title,
    run: () => lifeos.complete(id),
    done: "Completed",
    failed: "Could not complete it",
    undo: async () => {
      await change({
        title,
        run: () => lifeos.reopen(id),
        done: "Reopened",
        failed: "Could not reopen it",
      });
      reload();
    },
  });
  reload();
}
