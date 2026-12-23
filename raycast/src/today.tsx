import {
  Action,
  ActionPanel,
  Alert,
  confirmAlert,
  getPreferenceValues,
  Icon,
  Keyboard,
  List,
  openExtensionPreferences,
} from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { emptyState } from "./day.ts";
import { fromPreferences, type OpenAction } from "./lifeos.ts";
import { change, complete } from "./toasts.ts";

const { lifeos, isDevelopment } = fromPreferences(getPreferenceValues<Preferences>());

export default function Today() {
  const { data: today, isLoading, revalidate } = usePromise(lifeos.today);
  const open = today?.ok ? today.value : [];
  const empty = today && emptyState(today, isDevelopment);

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

  const reload = (
    <Action
      title="Reload"
      icon={Icon.ArrowClockwise}
      shortcut={Keyboard.Shortcut.Common.Refresh}
      onAction={revalidate}
    />
  );

  const item = (action: OpenAction) => (
    <List.Item
      key={action.id}
      icon={action.starred ? Icon.Star : Icon.Circle}
      title={action.title}
      subtitle={(action.project ?? action.routine)?.title}
      accessories={[
        ...(action.timing === "backlog" ? [{ text: action.do_date, tooltip: "Do Date" }] : []),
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
          {reload}
        </ActionPanel>
      }
    />
  );

  return (
    <List
      isLoading={isLoading}
      navigationTitle={isDevelopment ? "Today (Development Data)" : "Today"}
      searchBarPlaceholder="Search open Actions"
    >
      {empty && (
        <List.EmptyView
          title={empty.title}
          description={empty.subtitle}
          actions={
            <ActionPanel>
              {reload}
              <Action
                title="Open Extension Settings"
                icon={Icon.Gear}
                onAction={openExtensionPreferences}
              />
            </ActionPanel>
          }
        />
      )}
      <List.Section title="Backlog">
        {open.filter((a) => a.timing === "backlog").map(item)}
      </List.Section>
      <List.Section title="Today">
        {open.filter((a) => a.timing === "today").map(item)}
      </List.Section>
    </List>
  );
}
