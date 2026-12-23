/** What a person can do with a NeuroBit, a Person, or a Topic, in the list and on its page. */

import {
  Action,
  ActionPanel,
  Alert,
  confirmAlert,
  Form,
  Icon,
  Keyboard,
  useNavigation,
} from "@raycast/api";
import { useForm } from "@raycast/utils";
import { randomUUID } from "node:crypto";
import { useRef } from "react";
import { InteractionForm } from "./interaction-form.tsx";
import { canRate, nextStages, STAGE_TITLES } from "./knowledge-model.ts";
import type { ListedNeuroBit, MediaStage, Notable, NotableKind } from "./lifeos.ts";
import { DevelopmentNote, lifeos, screenTitle } from "./screen.tsx";
import { change } from "./toasts.ts";

const NOTABLE_NOTE_MAX_CHARS = 200;
const RATINGS = [5, 4, 3, 2, 1];

export function NeuroBitActions({
  neurobit,
  mark,
  onChange,
}: {
  neurobit: Omit<ListedNeuroBit, "topics">;
  mark: Notable | undefined;
  onChange: () => void;
}) {
  const { id, title, rating, url } = neurobit;

  async function setStage(stage: MediaStage) {
    if (rating !== null) {
      const confirmed = await confirmAlert({
        title: `Move “${title}” back to Viewing?`,
        message: `This clears its rating of ${rating}.`,
        primaryAction: { title: "Move", style: Alert.ActionStyle.Destructive },
      });
      if (!confirmed) return;
    }
    await change({
      title,
      run: () => lifeos.setStage(id, stage),
      done: `Moved to ${STAGE_TITLES[stage]}`,
      failed: "Could not move it",
    });
    onChange();
  }

  async function rate(next: number | null) {
    await change({
      title,
      run: () => lifeos.rate(id, next),
      done: next === null ? "Cleared the rating" : `Rated ${next} of 5`,
      failed: "Could not rate it",
    });
    onChange();
  }

  return (
    <>
      {url && <Action.OpenInBrowser url={url} shortcut={Keyboard.Shortcut.Common.Open} />}
      {nextStages(neurobit).map((stage) => (
        <Action
          key={stage}
          title={`Move to ${STAGE_TITLES[stage]}`}
          icon={stage === "completed" ? Icon.CheckCircle : Icon.Play}
          shortcut={{ modifiers: ["cmd", "shift"], key: stage === "completed" ? "return" : "v" }}
          onAction={() => setStage(stage)}
        />
      ))}
      {canRate(neurobit) && (
        <ActionPanel.Submenu
          title="Rate"
          icon={Icon.Star}
          shortcut={{ modifiers: ["cmd", "shift"], key: "r" }}
        >
          {RATINGS.map((stars) => (
            <Action
              key={stars}
              title={"★".repeat(stars)}
              icon={stars === rating ? Icon.Check : Icon.Star}
              onAction={() => rate(stars)}
            />
          ))}
          {rating !== null && (
            <Action title="Clear Rating" icon={Icon.XMarkCircle} onAction={() => rate(null)} />
          )}
        </ActionPanel.Submenu>
      )}
      <NotableAction kind="neurobit" itemId={id} title={title} mark={mark} onChange={onChange} />
    </>
  );
}

export function PersonActions({
  person,
  mark,
  onChange,
}: {
  person: { id: string; name: string };
  mark: Notable | undefined;
  onChange: () => void;
}) {
  return (
    <>
      <Action.Push
        title="Log Interaction"
        icon={Icon.SpeechBubble}
        shortcut={Keyboard.Shortcut.Common.New}
        target={<InteractionForm person={person} />}
        onPop={onChange}
      />
      <NotableAction
        kind="person"
        itemId={person.id}
        title={person.name}
        mark={mark}
        onChange={onChange}
      />
    </>
  );
}

interface NotableProps {
  kind: NotableKind;
  itemId: string;
  title: string;
}

function NotableAction({
  mark,
  onChange,
  ...item
}: NotableProps & { mark: Notable | undefined; onChange: () => void }) {
  async function unmark({ id }: Notable) {
    const confirmed = await confirmAlert({
      title: `Remove the Notable mark of “${item.title}”?`,
      message: "Its note goes with it. The item itself stays.",
      primaryAction: { title: "Remove", style: Alert.ActionStyle.Destructive },
    });
    if (!confirmed) return;
    await change({
      title: item.title,
      run: () => lifeos.unmarkNotable(id),
      done: "Removed the mark",
      failed: "Could not remove the mark",
    });
    onChange();
  }

  return mark ? (
    <Action
      title="Remove Notable Mark"
      icon={Icon.XMarkCircle}
      style={Action.Style.Destructive}
      shortcut={Keyboard.Shortcut.Common.Remove}
      onAction={() => unmark(mark)}
    />
  ) : (
    <Action.Push
      title="Mark Notable"
      icon={Icon.Trophy}
      shortcut={{ modifiers: ["cmd", "shift"], key: "n" }}
      target={<MarkNotable {...item} />}
      onPop={onChange}
    />
  );
}

function MarkNotable({ kind, itemId, title }: NotableProps) {
  const { pop } = useNavigation();
  const id = useRef(randomUUID());
  const { handleSubmit, itemProps } = useForm<{ note: string }>({
    validation: {
      note: (note = "") =>
        [...note.trim()].length > NOTABLE_NOTE_MAX_CHARS
          ? `The note is longer than ${NOTABLE_NOTE_MAX_CHARS} characters`
          : undefined,
    },
    async onSubmit({ note }) {
      const marked = await change({
        title,
        run: () => lifeos.markNotable({ id: id.current, kind, itemId, note }),
        done: "Marked Notable",
        failed: "Could not mark it",
      });
      if (marked.ok) pop();
    },
  });

  return (
    <Form
      navigationTitle={screenTitle("Mark Notable")}
      actions={
        <ActionPanel>
          <Action.SubmitForm title="Mark Notable" icon={Icon.Trophy} onSubmit={handleSubmit} />
        </ActionPanel>
      }
    >
      <DevelopmentNote />
      <Form.Description title="Notable" text={title} />
      <Form.TextField title="Why It Mattered" placeholder="Optional" {...itemProps.note} />
    </Form>
  );
}
