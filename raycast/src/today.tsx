import { Action, ActionPanel, Alert, confirmAlert, Icon, Keyboard, List } from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { ActionEdits } from "./action-edits.tsx";
import { EMPTY_TODAY } from "./day.ts";
import type { OpenAction } from "./lifeos.ts";
import { Empty, lifeos, Reload, screenTitle } from "./screen.tsx";
import { change, complete } from "./toasts.ts";

export default function Today() {
  const { data: today, isLoading, revalidate } = usePromise(lifeos.todayAndWaiting);
  const open = today?.ok ? today.value : [];

  async function moveToTomorrow({ id, title }: OpenAction) {
    await change({
      title,
      run: () => lifeos.moveToTomorrow(id),
      done: "Moved to tomorrow",
      failed: "Could not move it",
    });
    revalidate();
  }

  async function drop({ id, title }: OpenAction) {
    const confirmed = await confirmAlert({
      title: `Drop “${title}”?`,
      message:
        "Nothing is deleted. The LifeOS app lists it under Dropped, where you can restore it.",
      primaryAction: { title: "Drop", style: Alert.ActionStyle.Destructive },
    });
    if (!confirmed) return;
    await change({
      title,
      run: () => lifeos.drop(id),
      done: "Dropped",
      failed: "Could not drop it",
    });
    revalidate();
  }

  const item = (action: OpenAction) => (
    <List.Item
      key={action.id}
      icon={action.starred ? Icon.Star : Icon.Circle}
      title={action.title}
      subtitle={(action.project ?? action.routine)?.title}
      accessories={[
        ...(action.timing === "backlog" ? [{ text: action.do_date, tooltip: "Do Date" }] : []),
        ...(action.note ? [{ icon: Icon.Text, tooltip: action.note }] : []),
        ...(action.person ? [{ icon: Icon.Person, tooltip: action.person.title }] : []),
        ...(action.deadline
          ? [{ text: action.deadline, icon: Icon.Flag, tooltip: "Deadline" }]
          : []),
        ...(action.waiting_since
          ? [{ text: action.waiting_since, icon: Icon.Hourglass, tooltip: "Waiting since" }]
          : []),
        ...(action.time ? [{ text: action.time, icon: Icon.Clock }] : []),
        { tag: action.priority, tooltip: "Priority" },
      ]}
      actions={
        <ActionPanel>
          <Action
            title="Complete"
            icon={Icon.CheckCircle}
            onAction={() => complete(lifeos, action, revalidate)}
          />
          <Action
            title="Move to Tomorrow"
            icon={Icon.Calendar}
            shortcut={{ modifiers: ["cmd"], key: "t" }}
            onAction={() => moveToTomorrow(action)}
          />
          <Action
            title="Drop"
            icon={Icon.XMarkCircle}
            style={Action.Style.Destructive}
            shortcut={Keyboard.Shortcut.Common.Remove}
            onAction={() => drop(action)}
          />
          <ActionEdits action={action} reload={revalidate} />
          <Reload reload={revalidate} />
        </ActionPanel>
      }
    />
  );

  return (
    <List
      isLoading={isLoading}
      navigationTitle={screenTitle("Today")}
      searchBarPlaceholder="Search open Actions"
    >
      <Empty answer={today} words={EMPTY_TODAY} reload={revalidate} />
      <List.Section title="Backlog">
        {open.filter((a) => a.timing === "backlog").map(item)}
      </List.Section>
      <List.Section title="Today">
        {open.filter((a) => a.timing === "today").map(item)}
      </List.Section>
      <List.Section title="Waiting">{open.filter((a) => a.waiting_since).map(item)}</List.Section>
    </List>
  );
}
