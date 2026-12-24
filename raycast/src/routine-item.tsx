import { Action, ActionPanel, Color, Icon, Keyboard, List } from "@raycast/api";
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
  const isPaused = status === "paused";

  async function act(done: string, failed: string, run: () => Promise<Answer<unknown>>) {
    await change({ title, run, done, failed });
    reload();
  }

  return (
    <List.Item
      icon={isPaused ? { source: Icon.Pause, tintColor: Color.SecondaryText } : Icon.Repeat}
      title={title}
      subtitle={goal}
      accessories={[
        ...startAccessory(routine.starts_on),
        { text: daysText(routine), tooltip: "The days it comes by itself" },
        ...(isPaused ? [{ tag: "Paused" }] : []),
      ]}
      actions={
        <ActionPanel>
          {isPaused ? (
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
          {!isPaused && (
            <Action
              title="Pause Routine"
              icon={Icon.Pause}
              shortcut={{ modifiers: ["cmd", "shift"], key: "p" }}
              onAction={() => act("Paused", "Could not pause it", () => lifeos.pauseRoutine(id))}
            />
          )}
          {more}
        </ActionPanel>
      }
    />
  );
}
