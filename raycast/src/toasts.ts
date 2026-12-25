import { openExtensionPreferences, showToast, Toast } from "@raycast/api";
import type { Answer, LifeOs, LifeOsError, Titled } from "./lifeos.ts";

const openSettings: Toast.ActionOptions = {
  title: "Open Extension Settings",
  onAction: () => void openExtensionPreferences(),
};

/** Runs one change of what has this `title`, and says in a toast how it went. */
export async function change<A extends Answer<unknown>>({
  title,
  run,
  done,
  failed,
  explain = (error) => error.message,
  undo,
}: {
  title: string;
  run: () => Promise<A>;
  done: string;
  failed: string;
  explain?: (error: LifeOsError) => string;
  undo?: () => void;
}): Promise<A> {
  const toast = await showToast({ style: Toast.Style.Animated, title });
  const answer = await run();
  if (answer.ok) {
    toast.style = Toast.Style.Success;
    toast.title = done;
    toast.message = title;
    if (undo) toast.primaryAction = { title: "Undo", onAction: undo };
  } else {
    toast.style = Toast.Style.Failure;
    toast.title = failed;
    toast.message = explain(answer.error);
    if (answer.error.kind === "cli-not-found") {
      toast.primaryAction = openSettings;
    }
  }
  return answer;
}

/** `reload` runs after a failure too, because the Action may have changed elsewhere. */
export async function complete(lifeos: LifeOs, { id, title }: Titled, reload: () => void) {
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

/**
 * Says how something ended that can take longer than the window is open. It is
 * always a new toast. With the window closed, Raycast shows a new one at the
 * bottom of the screen, but not a change to an old one.
 */
export async function showEnd<T>(
  answer: Answer<T>,
  words: { done: (value: T) => Toast.Options; failed: string; noAnswer: string },
) {
  if (answer.ok) {
    await showToast({ style: Toast.Style.Success, ...words.done(answer.value) });
    return;
  }
  const { kind, message } = answer.error;
  await showToast({
    style: Toast.Style.Failure,
    title: kind === "unreachable" ? words.noAnswer : words.failed,
    message,
    primaryAction: kind === "cli-not-found" ? openSettings : undefined,
  });
}

/** Development holds test data, so LifeOS keeps no backups of it. */
export const NO_BACKUPS = {
  title: "Only the installed LifeOS has backups",
  message: "Choose Production in the extension's settings",
};

export async function showNoBackups() {
  await showToast({ style: Toast.Style.Failure, ...NO_BACKUPS, primaryAction: openSettings });
}
