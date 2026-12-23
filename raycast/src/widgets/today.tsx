import {
  Action,
  ActionPanel,
  getPreferenceValues,
  Icon,
  launchCommand,
  LaunchType,
  Widget,
} from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { cardItems, EMPTY_TODAY, emptyState } from "../day.ts";
import { fromPreferences } from "../lifeos.ts";
import { complete } from "../toasts.ts";

const { lifeos, isDevelopment } = fromPreferences(getPreferenceValues<Preferences>());

export default function Today() {
  const { data: today, isLoading, revalidate } = usePromise(lifeos.today);

  return (
    <Widget.List
      isLoading={isLoading}
      layout={Widget.List.Layout.Rows}
      actions={
        <ActionPanel>
          <Action
            title="Open Today"
            icon={Icon.List}
            onAction={() => launchCommand({ name: "today", type: LaunchType.UserInitiated })}
          />
        </ActionPanel>
      }
    >
      {today && <Widget.EmptyState {...emptyState(today, isDevelopment, EMPTY_TODAY)} />}
      {today?.ok &&
        cardItems(today.value).map((action) => (
          <Widget.List.Item
            key={action.id}
            id={action.id}
            icon={action.starred ? Icon.Star : Icon.Circle}
            title={action.title}
            subtitle={isDevelopment ? "Development data" : action.project?.title}
            accessories={
              action.timing === "backlog"
                ? [{ text: "Backlog" }]
                : action.time
                  ? [{ text: action.time }]
                  : []
            }
            actions={
              <ActionPanel>
                <Action
                  title="Complete"
                  icon={Icon.CheckCircle}
                  onAction={() => complete(lifeos, action, revalidate)}
                />
              </ActionPanel>
            }
          />
        ))}
    </Widget.List>
  );
}
