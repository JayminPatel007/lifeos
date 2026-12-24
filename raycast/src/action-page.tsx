import { Action, ActionPanel, Detail, Icon, useNavigation } from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { actionMarkdown, actionPlace, type FoundAction } from "./knowledge-model.ts";
import { FailedDetail, lifeos, Reload, screenTitle } from "./screen.tsx";
import { change, complete } from "./toasts.ts";
import { label } from "./words.ts";

/** One Action that a search found, whatever its day. A change goes back to the list. */
export function ActionPage({ found }: { found: FoundAction }) {
  const { pop } = useNavigation();
  const { data: answer, isLoading, revalidate } = usePromise(lifeos.action, [found]);

  if (answer?.ok === false) {
    return (
      <FailedDetail
        screen="Action"
        error={answer.error}
        cannot="Cannot show the Action"
        reload={revalidate}
      />
    );
  }
  if (!answer) return <Detail isLoading={isLoading} navigationTitle={screenTitle("Action")} />;

  const action = answer.value;
  const { id, title } = action;

  async function reopen() {
    await change({
      title,
      run: () => lifeos.reopen(id),
      done: "Reopened",
      failed: "Could not reopen it",
    });
    pop();
  }

  return (
    <Detail
      isLoading={isLoading}
      navigationTitle={screenTitle("Action")}
      markdown={actionMarkdown(action)}
      metadata={
        <Detail.Metadata>
          <Detail.Metadata.Label title="Action" text={actionPlace(action)} />
          {action.time && <Detail.Metadata.Label title="Time" text={action.time} />}
          <Detail.Metadata.Label title="Priority" text={label(action.priority)} />
        </Detail.Metadata>
      }
      actions={
        <ActionPanel>
          {action.state === "open" ? (
            <Action
              title="Complete"
              icon={Icon.CheckCircle}
              onAction={() => complete(lifeos, action, pop)}
            />
          ) : (
            <Action title="Reopen" icon={Icon.Circle} onAction={reopen} />
          )}
          <Reload reload={revalidate} />
        </ActionPanel>
      }
    />
  );
}
