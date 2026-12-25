import { Action, ActionPanel, Form, Icon, Keyboard, useNavigation } from "@raycast/api";
import { usePromise } from "@raycast/utils";
import {
  PRIORITIES,
  timeProblem,
  titleProblem,
  type Answer,
  type OpenAction,
  type Titled,
} from "./lifeos.ts";
import { lifeos, screenTitle } from "./screen.tsx";
import { TextForm } from "./text-form.tsx";
import { change } from "./toasts.ts";
import { TopicPicker } from "./topic-picker.tsx";
import { label } from "./words.ts";

/** Every change of an open Action that leaves it open. */
export function ActionEdits({ action, reload }: { action: OpenAction; reload: () => void }) {
  const { id, title } = action;

  async function edit(done: string, run: () => Promise<Answer<unknown>>, name = title) {
    const saved = await change({ title: name, run, done, failed: "Could not change it" });
    reload();
    return saved.ok;
  }

  return (
    <>
      <ActionPanel.Section>
        {action.timing && <Star action={action} edit={edit} />}
        <Action.PickDate
          title="Move to Day…"
          type={Action.PickDate.Type.Date}
          shortcut={{ modifiers: ["cmd", "shift"], key: "t" }}
          onChange={(day) => day && edit("Moved", () => lifeos.move(id, day))}
        />
        {action.waiting_since ? (
          <Action
            title="Stop Waiting"
            icon={Icon.Hourglass}
            onAction={() => edit("No longer waiting", () => lifeos.resume(id))}
          />
        ) : (
          <Action
            title="Mark Waiting"
            icon={Icon.Hourglass}
            onAction={() => edit("Waiting", () => lifeos.wait(id))}
          />
        )}
      </ActionPanel.Section>
      <ActionPanel.Section>
        <Action.Push
          title="Rename"
          icon={Icon.Pencil}
          shortcut={Keyboard.Shortcut.Common.Edit}
          target={
            <TextForm
              name="Rename Action"
              field="Title"
              value={title}
              problem={titleProblem}
              save={(text) => edit("Renamed", () => lifeos.rename(id, text), text)}
            />
          }
        />
        <ActionPanel.Submenu
          title="Set Priority"
          icon={Icon.Flag}
          shortcut={{ modifiers: ["cmd", "shift"], key: "p" }}
        >
          {PRIORITIES.map((priority) => (
            <Action
              key={priority}
              title={label(priority)}
              icon={priority === action.priority ? Icon.CheckCircle : Icon.Circle}
              onAction={() => edit("Priority set", () => lifeos.setPriority(id, priority))}
            />
          ))}
        </ActionPanel.Submenu>
        <Action.Push
          title="Set Time"
          icon={Icon.Clock}
          shortcut={{ modifiers: ["cmd", "shift"], key: "e" }}
          target={
            <TextForm
              name="Set Time"
              field="Time"
              value={action.time ?? ""}
              placeholder="15:30"
              info="Leave it empty for no time."
              problem={timeProblem}
              save={(time) =>
                edit(time ? "Time set" : "Time cleared", () => lifeos.setTime(id, time))
              }
            />
          }
        />
        {/* Its Routine is its link, and nobody can choose another. */}
        {!action.routine && (
          <ChoiceMenu
            title="Set Project"
            icon={Icon.Folder}
            shortcut={{ modifiers: ["cmd", "shift"], key: "j" }}
            load={lifeos.activeProjects}
            none="No Project"
            chosen={action.project?.id}
            choose={(project) => edit("Project set", () => lifeos.setProject(id, project))}
          />
        )}
        <ChoiceMenu
          title="Set NeuroBit"
          icon={Icon.LightBulb}
          shortcut={{ modifiers: ["cmd", "shift"], key: "n" }}
          load={lifeos.neurobits}
          none="No NeuroBit"
          chosen={action.neurobit_id ?? undefined}
          choose={(neurobit) => edit("NeuroBit set", () => lifeos.setNeuroBit(id, neurobit))}
        />
        <Action.Push
          title="Choose Topics"
          icon={Icon.Tag}
          shortcut={{ modifiers: ["cmd", "shift"], key: "l" }}
          target={
            <TopicsForm
              chosen={action.topic_ids}
              save={(topics) => edit("Topics set", () => lifeos.setTopics(id, topics))}
            />
          }
        />
      </ActionPanel.Section>
    </>
  );
}

function Star({
  action,
  edit,
}: {
  action: OpenAction;
  edit: (done: string, run: () => Promise<Answer<unknown>>) => Promise<boolean>;
}) {
  const [title, icon, done, run] =
    action.timing === "backlog"
      ? // The star of a past day stays, because it says what the day was for.
        ([
          "Star for Today",
          Icon.Star,
          "Starred for today",
          () => lifeos.starForToday(action.id),
        ] as const)
      : action.starred
        ? (["Remove Star", Icon.StarDisabled, "Star removed", () => lifeos.unstar(action)] as const)
        : (["Star", Icon.Star, "Starred", () => lifeos.star(action)] as const);
  return (
    <Action
      title={title}
      icon={icon}
      shortcut={Keyboard.Shortcut.Common.Pin}
      onAction={() => edit(done, run)}
    />
  );
}

/** One of many, or none. The choices load when the menu opens. */
function ChoiceMenu({
  title,
  icon,
  shortcut,
  load,
  none,
  chosen,
  choose,
}: {
  title: string;
  icon: Icon;
  shortcut: Keyboard.Shortcut;
  load: () => Promise<Answer<Titled[]>>;
  none: string;
  chosen: string | undefined;
  choose: (id: string | undefined) => void;
}) {
  const { data: choices, revalidate } = usePromise(load, [], { execute: false });
  const iconOf = (id?: string) => (id === chosen ? Icon.CheckCircle : Icon.Circle);

  return (
    <ActionPanel.Submenu
      title={title}
      icon={icon}
      shortcut={shortcut}
      isLoading={!choices}
      onOpen={revalidate}
    >
      <Action title={none} icon={iconOf()} onAction={() => choose(undefined)} />
      {choices?.ok &&
        choices.value.map(({ id, title }) => (
          <Action key={id} title={title} icon={iconOf(id)} onAction={() => choose(id)} />
        ))}
      {choices?.ok === false && (
        <Action title={choices.error.message} icon={Icon.Warning} onAction={revalidate} />
      )}
    </ActionPanel.Submenu>
  );
}

function TopicsForm({
  chosen,
  save,
}: {
  chosen: string[];
  save: (topicIds: string[]) => Promise<boolean>;
}) {
  const { pop } = useNavigation();
  const { data: topics, isLoading } = usePromise(lifeos.topics);

  // Without the Topics there is nothing to submit: it would unlink them all.
  return (
    <Form
      isLoading={isLoading}
      navigationTitle={screenTitle("Choose Topics")}
      actions={
        topics?.ok && (
          <ActionPanel>
            <Action.SubmitForm
              title="Save"
              onSubmit={async ({ topicIds }: { topicIds: string[] }) => {
                if (await save(topicIds)) pop();
              }}
            />
          </ActionPanel>
        )
      }
    >
      {topics?.ok && (
        <TopicPicker id="topicIds" topics={topics.value} defaultValue={chosen} info="Up to 5" />
      )}
      {topics?.ok === false && <Form.Description title="No Topics" text={topics.error.message} />}
    </Form>
  );
}
