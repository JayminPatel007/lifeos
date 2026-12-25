import { showToast, Toast } from "@raycast/api";
import { isDevelopment, lifeos } from "./screen.tsx";
import { showEnd, showNoBackups } from "./toasts.ts";
import { backupTime } from "./words.ts";

export default async function BackUpNow() {
  if (isDevelopment) return showNoBackups();
  await showToast({ style: Toast.Style.Animated, title: "Backing up LifeOS" });
  const made = await lifeos.backUp();
  await showEnd(made, {
    done: (backup) => ({ title: "Backed up LifeOS", message: backupTime(backup) }),
    failed: "Could not back up LifeOS",
    noAnswer: "No answer about the backup",
  });
}
