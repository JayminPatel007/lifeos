import { Action, ActionPanel, Alert, confirmAlert, Icon, Keyboard, List } from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { valueText, type Tracker } from "./lifeos.ts";
import { Empty, lifeos, Reload, screenTitle } from "./screen.tsx";
import { TextForm } from "./text-form.tsx";
import { change } from "./toasts.ts";

export default function LogTrackers() {
  const { data: answer, isLoading, revalidate } = usePromise(lifeos.trackers);

  return (
    <List
      isLoading={isLoading}
      navigationTitle={screenTitle("Log Trackers")}
      searchBarPlaceholder="Search Trackers"
    >
      <Empty
        answer={answer}
        words={{
          title: "No active Trackers",
          subtitle: "Add one in the LifeOS app",
          cannot: "Cannot show the Trackers",
        }}
        reload={revalidate}
      />
      {answer?.ok && (
        <List.Section title={answer.value.date}>
          {answer.value.trackers.map((tracker) => (
            <TrackerItem
              key={tracker.id}
              tracker={tracker}
              date={answer.value.date}
              reload={revalidate}
            />
          ))}
        </List.Section>
      )}
    </List>
  );
}

function TrackerItem({
  tracker,
  date,
  reload,
}: {
  tracker: Tracker;
  date: string;
  reload: () => void;
}) {
  const { id, name } = tracker;
  const value = valueText(tracker);

  async function record(raw: string): Promise<boolean> {
    const recorded = await change({
      title: name,
      run: () => lifeos.record(id, raw, date),
      done: `Recorded ${valueText({ ...tracker, value_today: raw })}`,
      failed: "Could not record it",
    });
    reload();
    return recorded.ok;
  }

  async function clear() {
    const confirmed = await confirmAlert({
      title: `Clear ${name} of ${date}?`,
      message: `This deletes the value “${value}”.`,
      primaryAction: { title: "Clear", style: Alert.ActionStyle.Destructive },
    });
    if (!confirmed) return;
    await change({
      title: name,
      run: () => lifeos.clearValue(id, date),
      done: "Cleared",
      failed: "Could not clear it",
    });
    reload();
  }

  return (
    <List.Item
      icon={value ? Icon.CheckCircle : Icon.Circle}
      title={name}
      accessories={[value ? { tag: value } : { text: "Not recorded" }]}
      actions={
        <ActionPanel>
          <RecordActions tracker={tracker} record={record} />
          {value && (
            <Action
              title="Clear Value"
              icon={Icon.Trash}
              style={Action.Style.Destructive}
              shortcut={Keyboard.Shortcut.Common.Remove}
              onAction={clear}
            />
          )}
          <Reload reload={reload} />
        </ActionPanel>
      }
    />
  );
}

function RecordActions({
  tracker,
  record,
}: {
  tracker: Tracker;
  record: (raw: string) => Promise<boolean>;
}) {
  const { name, kind, unit, value_today } = tracker;
  const iconOf = (raw: string) => (raw === value_today ? Icon.CheckCircle : Icon.Circle);

  switch (kind) {
    case "number":
      return (
        <Action.Push
          title="Record Value"
          icon={Icon.Pencil}
          target={
            <TextForm
              name={`Record ${name}`}
              field={unit ? `${name} (${unit})` : name}
              value={value_today ?? ""}
              problem={(text) => (text?.trim() ? undefined : "A value is required")}
              save={record}
            />
          }
        />
      );
    case "scale":
      return (
        <ActionPanel.Submenu title="Record Value" icon={Icon.Gauge}>
          {["1", "2", "3", "4", "5"].map((point) => (
            <Action key={point} title={point} icon={iconOf(point)} onAction={() => record(point)} />
          ))}
        </ActionPanel.Submenu>
      );
    case "yes-no":
      return (
        <>
          <Action title="Record Yes" icon={iconOf("yes")} onAction={() => record("yes")} />
          <Action title="Record No" icon={iconOf("no")} onAction={() => record("no")} />
        </>
      );
  }
}
