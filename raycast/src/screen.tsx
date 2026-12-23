import {
  Action,
  ActionPanel,
  getPreferenceValues,
  Icon,
  Keyboard,
  List,
  openExtensionPreferences,
} from "@raycast/api";
import type { ReactNode } from "react";
import { emptyState, type EmptyWords } from "./day.ts";
import { fromPreferences, type Answer } from "./lifeos.ts";

export const { lifeos, isDevelopment } = fromPreferences(getPreferenceValues<Preferences>());

export function screenTitle(name: string): string {
  return isDevelopment ? `${name} (Development Data)` : name;
}

export function Reload({ reload }: { reload: () => void }) {
  return (
    <Action
      title="Reload"
      icon={Icon.ArrowClockwise}
      shortcut={Keyboard.Shortcut.Common.Refresh}
      onAction={reload}
    />
  );
}

/** What a list shows without items. `children` are its actions when LifeOS answered. */
export function Empty({
  answer,
  words,
  reload,
  children,
}: {
  answer: Answer<unknown> | undefined;
  words: EmptyWords;
  reload: () => void;
  children?: ReactNode;
}) {
  if (!answer) return null;
  const { title, subtitle } = emptyState(answer, isDevelopment, words);
  return (
    <List.EmptyView
      title={title}
      description={subtitle}
      actions={
        <ActionPanel>
          {answer.ok && children}
          <Reload reload={reload} />
          <Action
            title="Open Extension Settings"
            icon={Icon.Gear}
            onAction={openExtensionPreferences}
          />
        </ActionPanel>
      }
    />
  );
}
