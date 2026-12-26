import { ActionPanel, Detail } from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { raycastMarkdown } from "./raycast-markdown.ts";
import { FailedDetail, lifeos, OpenSettings, Reload, screenTitle } from "./screen.tsx";

const SCREEN = "Guiding Principles";
const EMPTY =
  "# What do you live by?\n\nWrite your Guiding Principles in LifeOS, in **Alignment Zone**, under **Overview**.";

export default function GuidingPrinciples() {
  const { data: answer, isLoading, revalidate } = usePromise(lifeos.guidingPrinciples);

  if (answer?.ok === false) {
    return (
      <FailedDetail
        screen={SCREEN}
        error={answer.error}
        cannot="Cannot show your Guiding Principles"
        reload={revalidate}
      />
    );
  }
  return (
    <Detail
      isLoading={isLoading}
      navigationTitle={screenTitle(SCREEN)}
      markdown={answer && (raycastMarkdown(answer.value) || EMPTY)}
      actions={
        <ActionPanel>
          <Reload reload={revalidate} />
          <OpenSettings />
        </ActionPanel>
      }
    />
  );
}
