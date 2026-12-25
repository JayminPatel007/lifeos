import {
  Action,
  ActionPanel,
  Detail,
  Form,
  getPreferenceValues,
  Icon,
  Keyboard,
  List,
  openExtensionPreferences,
} from "@raycast/api";
import type { ReactNode } from "react";
import { emptyState, type EmptyWords } from "./day.ts";
import { failureState } from "./failure.ts";
import { fromPreferences, type Answer, type LifeOsError } from "./lifeos.ts";
import { plain } from "./plain.ts";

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

export function OpenSettings() {
  return (
    <Action title="Open Extension Settings" icon={Icon.Gear} onAction={openExtensionPreferences} />
  );
}

/** The actions of a screen with nothing on it. */
export function EmptyActions({ reload, children }: { reload: () => void; children?: ReactNode }) {
  return (
    <ActionPanel>
      {children}
      <Reload reload={reload} />
      <OpenSettings />
    </ActionPanel>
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
      actions={<EmptyActions reload={reload}>{answer.ok && children}</EmptyActions>}
    />
  );
}

interface Failure {
  error: LifeOsError;
  /** Such as "Cannot show the review". */
  cannot: string;
}

export function FailedList({ error, cannot, reload }: Failure & { reload: () => void }) {
  const { title, subtitle } = failureState(error, cannot);
  return (
    <List.EmptyView
      title={title}
      description={subtitle}
      actions={<EmptyActions reload={reload} />}
    />
  );
}

export function FailedDetail({
  error,
  cannot,
  reload,
  screen,
}: Failure & { reload: () => void; screen: string }) {
  const { title, subtitle } = failureState(error, cannot);
  return (
    <Detail
      navigationTitle={screenTitle(screen)}
      markdown={`# ${title}\n\n${plain(subtitle)}`}
      actions={<EmptyActions reload={reload} />}
    />
  );
}

/** For a form whose data did not come. */
export function FailedFields({ error, cannot }: Failure) {
  const { title, subtitle } = failureState(error, cannot);
  return <Form.Description title={title} text={subtitle} />;
}

export function DevelopmentNote() {
  return isDevelopment ? (
    <Form.Description text="This changes the development data, not your own. Choose Production in the extension's settings." />
  ) : null;
}
