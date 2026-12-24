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
import { usePromise } from "@raycast/utils";
import { GoalForm, ProjectForm, RoutineForm } from "./goal-forms.tsx";
import {
  GOAL_CHANGES,
  measure,
  PROJECT_CHANGES,
  type Goal,
  type Project,
  type ShownGoal,
} from "./lifeos.ts";
import { ProjectActions } from "./project-actions.tsx";
import { RoutineItem } from "./routine-item.tsx";
import { Empty, lifeos, Reload, screenTitle } from "./screen.tsx";
import { change } from "./toasts.ts";
import { label } from "./words.ts";

/** One Goal with its Projects and Routines. */
export function GoalScreen({
  id,
  title,
  reloadGoals,
}: {
  id: string;
  title: string;
  reloadGoals: () => void;
}) {
  const { data: answer, isLoading, revalidate } = usePromise(lifeos.goal, [id]);
  const goal = answer?.ok ? answer.value : undefined;

  function reload() {
    revalidate();
    reloadGoals();
  }

  const more = (
    <ActionPanel.Section>
      <Action.Push
        title="Create Project"
        icon={Icon.Plus}
        shortcut={Keyboard.Shortcut.Common.New}
        target={<ProjectForm goalId={id} reload={reload} />}
      />
      <Action.Push
        title="Create Routine"
        icon={Icon.Repeat}
        shortcut={{ modifiers: ["cmd", "shift"], key: "n" }}
        target={<RoutineForm goalId={id} reload={reload} />}
      />
      <Reload reload={reload} />
    </ActionPanel.Section>
  );

  return (
    <List
      isLoading={isLoading}
      navigationTitle={screenTitle(goal?.title ?? title)}
      searchBarPlaceholder="Search its Projects and Routines"
    >
      <Empty
        answer={answer}
        words={{
          title: "Nothing found",
          subtitle: "Search for another title",
          cannot: "Cannot show the Goal",
        }}
        reload={reload}
      />
      {goal && (
        <>
          <List.Section title="Goal">
            <List.Item
              icon={Icon.BullsEye}
              title={goal.title}
              subtitle={goal.aspiration.title}
              accessories={goalAccessories(goal)}
              actions={
                <ActionPanel>
                  <Action.Push
                    title="Edit Goal"
                    icon={Icon.Pencil}
                    shortcut={Keyboard.Shortcut.Common.Edit}
                    target={<GoalForm goal={goal} reload={reload} />}
                  />
                  <GoalStatusActions goal={goal} reload={reload} />
                  {more}
                </ActionPanel>
              }
            />
          </List.Section>
          <List.Section title="Projects">
            {goal.projects.map((project) => (
              <List.Item
                key={project.id}
                icon={Icon.Folder}
                title={project.title}
                accessories={[targetAccessory(project.target), statusAccessory(project.status)]}
                actions={
                  <ActionPanel>
                    <Action.Push
                      title="Edit Project"
                      icon={Icon.Pencil}
                      shortcut={Keyboard.Shortcut.Common.Edit}
                      target={<ProjectForm goalId={id} project={project} reload={reload} />}
                    />
                    <Action.Push
                      title="Show Actions"
                      icon={Icon.List}
                      shortcut={Keyboard.Shortcut.Common.Open}
                      target={<ProjectActions project={project} />}
                    />
                    <ProjectStatusActions project={project} reload={reload} />
                    {more}
                  </ActionPanel>
                }
              />
            ))}
          </List.Section>
          <List.Section title="Routines">
            {goal.routines.map((routine) => (
              <RoutineItem key={routine.id} routine={routine} reload={reload} more={more} />
            ))}
          </List.Section>
        </>
      )}
    </List>
  );
}

export function GoalStatusActions({ goal, reload }: { goal: Goal; reload: () => void }) {
  async function set(to: Goal["status"]) {
    const confirmed =
      to !== "dropped" ||
      (await confirmAlert({
        title: `Drop “${goal.title}”?`,
        message:
          "Its Projects that are not completed and its open Actions are dropped too, and its Routines bring no more. Nothing is deleted. You can reopen the Goal and each Project, and restore each Action in the LifeOS app.",
        primaryAction: { title: "Drop", style: Alert.ActionStyle.Destructive },
      }));
    if (!confirmed) return;
    await change({
      title: goal.title,
      run: () => lifeos.setGoalStatus(goal.id, to),
      done: `The Goal is ${label(to)}`,
      failed: "Could not change the Goal",
    });
    reload();
  }

  return GOAL_CHANGES[goal.status].map(({ title, to }) =>
    to === "dropped" ? (
      <Action
        key={to}
        title={`${title} Goal`}
        icon={Icon.XMarkCircle}
        style={Action.Style.Destructive}
        shortcut={Keyboard.Shortcut.Common.Remove}
        onAction={() => set(to)}
      />
    ) : (
      <Action
        key={to}
        title={`${title} Goal`}
        icon={to === "completed" ? Icon.CheckCircle : Icon.Play}
        onAction={() => set(to)}
      />
    ),
  );
}

const PROJECT_ICONS = {
  planned: Icon.Circle,
  active: Icon.Play,
  "on-hold": Icon.Pause,
  completed: Icon.CheckCircle,
  dropped: Icon.XMarkCircle,
} satisfies Record<Project["status"], Icon>;

function ProjectStatusActions({ project, reload }: { project: Project; reload: () => void }) {
  async function set(to: Project["status"]) {
    const confirmed =
      to !== "dropped" ||
      (await confirmAlert({
        title: `Drop “${project.title}”?`,
        message:
          "Its open Actions are dropped too. Nothing is deleted. You can reopen the Project, and restore each Action in the LifeOS app.",
        primaryAction: { title: "Drop", style: Alert.ActionStyle.Destructive },
      }));
    if (!confirmed) return;
    await change({
      title: project.title,
      run: () => lifeos.setProjectStatus(project.id, to),
      done: `The Project is ${label(to)}`,
      failed: "Could not change the Project",
    });
    reload();
  }

  return PROJECT_CHANGES[project.status].map(({ title, to }) => (
    <Action
      key={to}
      title={to === "dropped" ? `${title} Project` : title}
      icon={PROJECT_ICONS[to]}
      {...(to === "dropped" && {
        style: Action.Style.Destructive,
        shortcut: Keyboard.Shortcut.Common.Remove,
      })}
      onAction={() => set(to)}
    />
  ));
}

function goalAccessories(goal: ShownGoal) {
  const { topics, target, status } = goal;
  const text = measure(goal);
  return [
    ...topics.map((topic) => ({ tag: topic.title, tooltip: "Topic" })),
    ...(text ? [{ text, icon: Icon.LineChart, tooltip: "The Tracker that measures it" }] : []),
    targetAccessory(target),
    statusAccessory(status),
  ];
}

export function targetAccessory(day: string): List.Item.Accessory {
  return { text: day, icon: Icon.Calendar, tooltip: "Target" };
}

export function statusAccessory(word: string): List.Item.Accessory {
  return {
    tag: { value: label(word), color: word === "active" ? Color.Green : Color.SecondaryText },
  };
}
