import { Action, ActionPanel, Icon, Keyboard, List } from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { useState } from "react";
import { startAccessory } from "./routine-item.tsx";
import { GoalScreen, GoalStatusActions, statusAccessory, targetAccessory } from "./goal.tsx";
import { GoalForm } from "./goal-forms.tsx";
import type { Goal } from "./lifeos.ts";
import { Empty, lifeos, Reload, screenTitle } from "./screen.tsx";

const FILTERS = {
  open: { title: "Open Goals", statuses: ["not-started", "active"] },
  completed: { title: "Completed Goals", statuses: ["completed"] },
  dropped: { title: "Dropped Goals", statuses: ["dropped"] },
} satisfies Record<string, { title: string; statuses: Goal["status"][] }>;
type Filter = keyof typeof FILTERS;

export default function Goals() {
  const [filter, setFilter] = useState<Filter>("open");
  const { data: goals, isLoading, revalidate } = usePromise(lifeos.goals);
  const statuses: Goal["status"][] = FILTERS[filter].statuses;
  const shown = goals?.ok ? goals.value.filter((goal) => statuses.includes(goal.status)) : [];
  const aspirations = new Map(shown.map(({ aspiration }) => [aspiration.id, aspiration.title]));

  const create = (aspirationId?: string) => (
    <Action.Push
      title="Create Goal"
      icon={Icon.Plus}
      shortcut={Keyboard.Shortcut.Common.New}
      target={<GoalForm aspirationId={aspirationId} reload={revalidate} />}
    />
  );

  return (
    <List
      isLoading={isLoading}
      navigationTitle={screenTitle("Goals and Projects")}
      searchBarPlaceholder="Search Goals and Life Aspirations"
      searchBarAccessory={
        <List.Dropdown
          tooltip="Status"
          value={filter}
          onChange={(value) => setFilter(value as Filter)}
        >
          {Object.entries(FILTERS).map(([value, { title }]) => (
            <List.Dropdown.Item key={value} value={value} title={title} />
          ))}
        </List.Dropdown>
      }
    >
      <Empty
        answer={goals}
        words={{
          title: `No ${FILTERS[filter].title}`,
          subtitle: "Create one here, or choose another status",
          cannot: "Cannot show the Goals",
        }}
        reload={revalidate}
      >
        {create()}
      </Empty>
      {[...aspirations].map(([aspirationId, title]) => (
        <List.Section key={aspirationId} title={title}>
          {shown
            .filter((goal) => goal.aspiration.id === aspirationId)
            .map((goal) => (
              <List.Item
                key={goal.id}
                icon={Icon.BullsEye}
                title={goal.title}
                keywords={goal.aspiration.title.split(/\s+/)}
                accessories={[
                  ...(goal.status === "not-started" ? startAccessory(goal.starts_on) : []),
                  targetAccessory(goal.target),
                  statusAccessory(goal.status),
                ]}
                actions={
                  <ActionPanel>
                    <Action.Push
                      title="Open Goal"
                      icon={Icon.ArrowRight}
                      target={
                        <GoalScreen id={goal.id} title={goal.title} reloadGoals={revalidate} />
                      }
                    />
                    <Action.Push
                      title="Edit Goal"
                      icon={Icon.Pencil}
                      shortcut={Keyboard.Shortcut.Common.Edit}
                      target={<GoalForm goal={goal} reload={revalidate} />}
                    />
                    <GoalStatusActions goal={goal} reload={revalidate} />
                    {create(aspirationId)}
                    <Reload reload={revalidate} />
                  </ActionPanel>
                }
              />
            ))}
        </List.Section>
      ))}
    </List>
  );
}
