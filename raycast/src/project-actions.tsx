import { Action, ActionPanel, Icon, Keyboard, List } from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { AddActionForm } from "./add-action.tsx";
import type { Titled } from "./lifeos.ts";
import { Empty, lifeos, Reload, screenTitle } from "./screen.tsx";
import { complete } from "./toasts.ts";

/** The open Actions of one Project, whatever their day. */
export function ProjectActions({ project }: { project: Titled }) {
  const { data: answer, isLoading, revalidate } = usePromise(lifeos.projectActions, [project.id]);
  const addAction = (
    <Action.Push
      title="Add Action"
      icon={Icon.Plus}
      shortcut={Keyboard.Shortcut.Common.New}
      target={<AddActionForm project={project} />}
      onPop={revalidate}
    />
  );

  return (
    <List
      isLoading={isLoading}
      navigationTitle={screenTitle(project.title)}
      searchBarPlaceholder="Search its open Actions"
    >
      <Empty
        answer={answer}
        words={{
          title: "No open Actions",
          subtitle: "Add the next one",
          cannot: "Cannot show its Actions",
        }}
        reload={revalidate}
      >
        {addAction}
      </Empty>
      {answer?.ok &&
        answer.value.map((action) => (
          <List.Item
            key={action.id}
            icon={Icon.Circle}
            title={action.title}
            accessories={[
              { text: action.do_date, icon: Icon.Calendar, tooltip: "Do Date" },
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
                {addAction}
                <Reload reload={revalidate} />
              </ActionPanel>
            }
          />
        ))}
    </List>
  );
}
