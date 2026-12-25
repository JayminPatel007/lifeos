import { Action, ActionPanel, Icon, Keyboard, List } from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { RoutineForm } from "./goal-forms.tsx";
import type { Routine } from "./lifeos.ts";
import { RoutineItem } from "./routine-item.tsx";
import { Empty, lifeos, Reload, screenTitle } from "./screen.tsx";

export default function Routines() {
  const { data: routines, isLoading, revalidate } = usePromise(lifeos.routines);

  const create = (
    <Action.Push
      title="Create Routine"
      icon={Icon.Plus}
      shortcut={Keyboard.Shortcut.Common.New}
      target={<RoutineForm reload={revalidate} />}
    />
  );
  const more = (
    <ActionPanel.Section>
      {create}
      <Reload reload={revalidate} />
    </ActionPanel.Section>
  );
  const items = (status: Routine["status"]) =>
    routines?.ok &&
    routines.value
      .filter((routine) => routine.status === status)
      .map((routine) => (
        <RoutineItem
          key={routine.id}
          routine={routine}
          goal={routine.goal?.title ?? "Upkeep"}
          reload={revalidate}
          more={more}
        />
      ));

  return (
    <List
      isLoading={isLoading}
      navigationTitle={screenTitle("Routines")}
      searchBarPlaceholder="Search Routines"
    >
      <Empty
        answer={routines}
        words={{
          title: "No Routines",
          subtitle: "Create one here, for a Goal or as upkeep",
          cannot: "Cannot show the Routines",
        }}
        reload={revalidate}
      >
        {create}
      </Empty>
      <List.Section title="Active">{items("active")}</List.Section>
      <List.Section title="Paused">{items("paused")}</List.Section>
      <List.Section title="Dropped">{items("dropped")}</List.Section>
    </List>
  );
}
