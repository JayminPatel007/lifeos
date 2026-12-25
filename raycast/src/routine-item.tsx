import {
  Action,
  ActionPanel,
  Alert,
  Color,
  confirmAlert,
  Icon,
  Keyboard,
  List,
} from "@raycast/api";
import type { ReactNode } from "react";
import { dateOf } from "./cli.ts";
import { RoutineForm } from "./goal-forms.tsx";
import type { Answer, Routine } from "./lifeos.ts";
import { lifeos } from "./screen.tsx";
import { change } from "./toasts.ts";
import { daysText } from "./words.ts";

/** When a Goal or a Routine starts by itself, until that day. */
export function startAccessory(day: string | null): List.Item.Accessory[] {
  if (day === null || dateOf(day) <= new Date()) return [];
  return [{ date: dateOf(day), icon: Icon.Clock, tooltip: "Starts by itself on this day" }];
}

const STOPPED = {
  paused: { icon: Icon.Pause, tag: "Paused" },
  dropped: { icon: Icon.XMarkCircle, tag: "Dropped" },
};

/** `more` holds the actions of the screen itself. */
export function RoutineItem({
  routine,
  goal,
  reload,
  more,
}: {
  routine: Routine;
  goal?: string;
  reload: () => void;
  more: ReactNode;
}) {
  const { id, title, status } = routine;
  const stopped = status === "active" ? undefined : STOPPED[status];

  async function act(done: string, failed: string, run: () => Promise<Answer<unknown>>) {
    await change({ title, run, done, failed });
    reload();
  }
  async function drop() {
    const confirmed = await confirmAlert({
      title: `Drop “${title}”?`,
      message:
        "It no longer comes, and its open Actions are dropped too. Nothing is deleted, and what you did stays. You can resume the Routine, and restore each Action in the LifeOS app.",
      primaryAction: { title: "Drop", style: Alert.ActionStyle.Destructive },
    });
    if (confirmed) await act("Dropped", "Could not drop it", () => lifeos.dropRoutine(id));
  }

  return (
    <List.Item
      icon={stopped ? { source: stopped.icon, tintColor: Color.SecondaryText } : Icon.Repeat}
      title={title}
      subtitle={goal}
      accessories={[
        ...startAccessory(routine.starts_on),
        { text: daysText(routine), tooltip: "The days it comes by itself" },
        ...(stopped ? [{ tag: stopped.tag }] : []),
      ]}
      actions={
        <ActionPanel>
          {stopped ? (
            <Action
              title="Resume Routine"
              icon={Icon.Play}
              onAction={() => act("Resumed", "Could not resume it", () => lifeos.resumeRoutine(id))}
            />
          ) : (
            <Action
              title="Add to Today"
              icon={Icon.Plus}
              onAction={() =>
                act("On today's list", "Could not add it to today", () =>
                  lifeos.addRoutineToday(id),
                )
              }
            />
          )}
          <Action.Push
            title="Edit Routine"
            icon={Icon.Pencil}
            shortcut={Keyboard.Shortcut.Common.Edit}
            target={<RoutineForm routine={routine} reload={reload} />}
          />
          {!stopped && (
            <Action
              title="Pause Routine"
              icon={Icon.Pause}
              shortcut={{ modifiers: ["cmd", "shift"], key: "p" }}
              onAction={() => act("Paused", "Could not pause it", () => lifeos.pauseRoutine(id))}
            />
          )}
          {status !== "dropped" && (
            <Action
              title="Drop Routine"
              icon={Icon.XMarkCircle}
              style={Action.Style.Destructive}
              shortcut={Keyboard.Shortcut.Common.Remove}
              onAction={drop}
            />
          )}
          {more}
        </ActionPanel>
      }
    />
  );
}
