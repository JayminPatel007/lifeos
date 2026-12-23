import { Action, ActionPanel, Alert, confirmAlert, Form, Icon, Keyboard } from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { useState, type ReactNode } from "react";
import {
  keepBoth,
  refresh,
  save,
  settle,
  takeNewer,
  type Draft,
  type SaveResult,
  type TextSource,
} from "./draft.ts";
import type { LifeOsError } from "./lifeos.ts";
import { DevelopmentNote, EmptyActions, FailedFields, Reload, screenTitle } from "./screen.tsx";
import { change } from "./toasts.ts";

/**
 * A form for one long text of LifeOS. It never saves over a text that changed
 * elsewhere. `textId` tells the texts apart that one form can show, and each
 * keeps what is typed in it.
 */
export function EditText({
  screen,
  field,
  what,
  textId,
  source,
  onSaved,
  children,
}: {
  screen: string;
  field: string;
  /** What the text is for, such as its day. */
  what: string;
  textId: string;
  source: TextSource;
  onSaved?: () => void;
  children?: ReactNode;
}) {
  const [drafts, setDrafts] = useState<Record<string, Draft>>({});
  const draft = drafts[textId];
  const put = (next: Draft) => setDrafts((all) => ({ ...all, [textId]: next }));

  const {
    data: latest,
    isLoading,
    revalidate,
  } = usePromise(
    async (id: string) => {
      const answer = await source.read();
      if (answer.ok) setDrafts((all) => ({ ...all, [id]: refresh(all[id], answer.value) }));
      return answer;
    },
    [textId],
  );

  async function submit() {
    if (!draft) return;
    const result = await change<SaveResult>({
      title: what,
      run: () => save(draft, source),
      done: "Saved",
      failed: "Could not save it",
      explain: explainSave,
    });
    setDrafts((all) => {
      const current = all[textId];
      return current ? { ...all, [textId]: settle(current, result) } : all;
    });
    if (result.ok) onSaved?.();
  }

  async function loadNewer(newer: NonNullable<Draft["newer"]>) {
    const confirmed = await confirmAlert({
      title: "Load the newer text?",
      message: "It replaces what you typed here.",
      primaryAction: { title: "Load", style: Alert.ActionStyle.Destructive },
    });
    if (confirmed) put(takeNewer(newer));
  }

  const newer = draft?.newer;
  return (
    <Form
      isLoading={isLoading}
      navigationTitle={screenTitle(screen)}
      actions={
        draft ? (
          <ActionPanel>
            <Action.SubmitForm title={`Save ${field}`} icon={Icon.Check} onSubmit={submit} />
            {newer && (
              <>
                <Action
                  title="Put the Newer Text Above Mine"
                  icon={Icon.PlusTopRightSquare}
                  shortcut={{ modifiers: ["cmd", "shift"], key: "k" }}
                  onAction={() => put(keepBoth(draft.typed, newer))}
                />
                <Action
                  title="Load the Newer Text"
                  icon={Icon.Download}
                  style={Action.Style.Destructive}
                  shortcut={Keyboard.Shortcut.Common.Open}
                  onAction={() => loadNewer(newer)}
                />
              </>
            )}
            <Reload reload={revalidate} />
          </ActionPanel>
        ) : (
          <EmptyActions reload={revalidate} />
        )
      }
    >
      <DevelopmentNote />
      {children}
      {latest?.ok === false && !isLoading && (
        <FailedFields error={latest.error} cannot={`Cannot show the ${field.toLowerCase()}`} />
      )}
      {newer && (
        <Form.Description
          title="Changed Elsewhere"
          text={`Your text below is not saved. LifeOS has this newer one:\n\n${newer.text.trim() || "(It is empty now.)"}`}
        />
      )}
      {draft && (
        <Form.TextArea
          key={textId}
          id={`text-${textId}`}
          title={field}
          value={draft.typed}
          onChange={(typed) =>
            setDrafts((all) => {
              const current = all[textId];
              return current ? { ...all, [textId]: { ...current, typed } } : all;
            })
          }
        />
      )}
    </Form>
  );
}

function explainSave(error: LifeOsError): string {
  switch (error.kind) {
    case "stale":
      return "It changed elsewhere. Your text is kept here, and the newer one is above it.";
    case "unreachable":
      return `${error.message} Your text is kept here. Save it again.`;
    default:
      return error.message;
  }
}
