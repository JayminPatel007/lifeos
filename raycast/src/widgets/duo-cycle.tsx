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
import { dayInWords } from "../dates.ts";
import { fromPreferences } from "../lifeos.ts";
import { noCycleState, weekOfCycle } from "../week.ts";

const { lifeos, isDevelopment } = fromPreferences(getPreferenceValues<Preferences>());

export default function DuoCycle() {
  const { data: answer, isLoading } = usePromise(lifeos.currentDuoCycle);
  const none = answer && noCycleState(answer);

  return (
    <Widget.List
      isLoading={isLoading}
      layout={Widget.List.Layout.Rows}
      actions={
        <ActionPanel>
          <Action
            title="Open DuoCycle"
            icon={Icon.List}
            onAction={() => launchCommand({ name: "duo-cycle", type: LaunchType.UserInitiated })}
          />
        </ActionPanel>
      }
    >
      {none && <Widget.EmptyState {...none} />}
      {answer?.ok && (
        <Widget.List.Item
          id="week"
          icon={Icon.Calendar}
          title={weekOfCycle(answer.value.week)}
          subtitle={isDevelopment ? "Development data" : `Ends ${dayInWords(answer.value.end)}`}
        />
      )}
      {answer?.ok &&
        answer.value.priorities.map(({ number, title, goal, achieved }) => (
          <Widget.List.Item
            key={number}
            id={String(number)}
            icon={achieved ? Icon.CheckCircle : Icon.Circle}
            title={title}
            subtitle={goal?.title}
          />
        ))}
    </Widget.List>
  );
}
