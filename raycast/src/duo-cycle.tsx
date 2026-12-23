import { Action, ActionPanel, Icon, List } from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { dateInWords } from "./dates.ts";
import type { DuoPriority } from "./lifeos.ts";
import { EmptyActions, lifeos, Reload, screenTitle } from "./screen.tsx";
import { change } from "./toasts.ts";
import { noCycleState, weekOfCycle } from "./week.ts";

export default function DuoCycle() {
  const { data: answer, isLoading, revalidate } = usePromise(lifeos.currentDuoCycle);
  const cycle = answer?.ok ? answer.value : undefined;
  const none = answer && noCycleState(answer);

  async function mark(cycleId: string, priority: DuoPriority, achieved: boolean) {
    await change({
      title: priority.title,
      run: () => lifeos.markAchieved(cycleId, priority, achieved),
      done: achieved ? "Marked achieved" : "Marked not achieved",
      failed: "Could not mark it",
    });
    revalidate();
  }

  return (
    <List isLoading={isLoading} navigationTitle={screenTitle("DuoCycle")}>
      {none && (
        <List.EmptyView
          title={none.title}
          description={none.subtitle}
          actions={<EmptyActions reload={revalidate} />}
        />
      )}
      {cycle && (
        <List.Section
          title={weekOfCycle(cycle.week)}
          subtitle={`${dateInWords(cycle.start)} to ${dateInWords(cycle.end)}`}
        >
          {cycle.priorities.map((priority) => (
            <List.Item
              key={priority.number}
              icon={priority.achieved ? Icon.CheckCircle : Icon.Circle}
              title={priority.title}
              subtitle={priority.goal?.title}
              accessories={priority.achieved ? [{ text: "Achieved" }] : []}
              actions={
                <ActionPanel>
                  <Action
                    title={priority.achieved ? "Mark Not Achieved" : "Mark Achieved"}
                    icon={priority.achieved ? Icon.Circle : Icon.CheckCircle}
                    onAction={() => mark(cycle.id, priority, !priority.achieved)}
                  />
                  <Reload reload={revalidate} />
                </ActionPanel>
              }
            />
          ))}
        </List.Section>
      )}
    </List>
  );
}
