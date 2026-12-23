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
import { emptyState, EMPTY_TRACKERS } from "../day.ts";
import { fromPreferences, valueText } from "../lifeos.ts";

const { lifeos, isDevelopment } = fromPreferences(getPreferenceValues<Preferences>());

export default function Trackers() {
  const { data: answer, isLoading } = usePromise(lifeos.trackers);
  const trackers = answer?.ok ? answer.value.trackers : [];

  return (
    <Widget.List
      isLoading={isLoading}
      layout={Widget.List.Layout.Rows}
      actions={
        <ActionPanel>
          <Action
            title="Log Trackers"
            icon={Icon.LineChart}
            onAction={() => launchCommand({ name: "log-trackers", type: LaunchType.UserInitiated })}
          />
        </ActionPanel>
      }
    >
      {answer && <Widget.EmptyState {...emptyState(answer, isDevelopment, EMPTY_TRACKERS)} />}
      {trackers.map((tracker) => (
        <Widget.List.Item
          key={tracker.id}
          id={tracker.id}
          icon={tracker.value_today === null ? Icon.Circle : Icon.CheckCircle}
          title={tracker.name}
          subtitle={isDevelopment ? "Development data" : undefined}
          accessories={[{ text: valueText(tracker) ?? "Not recorded" }]}
        />
      ))}
    </Widget.List>
  );
}
