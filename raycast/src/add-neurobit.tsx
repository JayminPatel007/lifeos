import { Action, ActionPanel, Form, Icon } from "@raycast/api";
import { useForm, usePromise } from "@raycast/utils";
import { KIND_TITLES, urlProblem } from "./knowledge-model.ts";
import { NEUROBIT_KINDS, titleProblem, type NeuroBitKind } from "./lifeos.ts";
import { useCreate } from "./saving.ts";
import { DevelopmentNote, FailedFields, lifeos, Reload, screenTitle } from "./screen.tsx";
import { TopicPicker, topicsProblem } from "./topic-picker.tsx";

interface Values {
  title: string;
  kind: string;
  url: string;
  body: string;
  topicIds: string[];
}

export default function AddNeuroBit() {
  const { data: topics, isLoading, revalidate } = usePromise(lifeos.topics);
  const create = useCreate();

  const { handleSubmit, itemProps, setValue, focus } = useForm<Values>({
    initialValues: { title: "", kind: "media", url: "", body: "", topicIds: [] },
    validation: { title: titleProblem, url: urlProblem, topicIds: topicsProblem },
    async onSubmit({ kind, ...fields }) {
      const added = await create(fields.title, (id) =>
        lifeos.addNeuroBit({ id, kind: kind as NeuroBitKind, ...fields }),
      );
      if (!added) return;
      setValue("title", "");
      setValue("url", "");
      setValue("body", "");
      setValue("topicIds", []);
      focus("title");
    },
  });

  return (
    <Form
      isLoading={isLoading}
      navigationTitle={screenTitle("Add NeuroBit")}
      actions={
        <ActionPanel>
          <Action.SubmitForm title="Add NeuroBit" icon={Icon.Plus} onSubmit={handleSubmit} />
          <Reload reload={revalidate} />
        </ActionPanel>
      }
    >
      <DevelopmentNote />
      <Form.TextField title="Title" placeholder="Why We Sleep" {...itemProps.title} />
      <Form.Dropdown
        title="Kind"
        info="It never changes. New Media is in Plan."
        {...itemProps.kind}
      >
        {NEUROBIT_KINDS.map((kind) => (
          <Form.Dropdown.Item key={kind} value={kind} title={KIND_TITLES[kind]} />
        ))}
      </Form.Dropdown>
      <Form.TextField title="URL" placeholder="Optional" {...itemProps.url} />
      <Form.TextArea
        title="Text"
        placeholder="Optional, such as why it is on your list"
        {...itemProps.body}
      />
      <TopicPicker topics={topics?.ok ? topics.value : []} {...itemProps.topicIds} />
      {topics?.ok === false && (
        <FailedFields error={topics.error} cannot="Cannot list your Topics" />
      )}
    </Form>
  );
}
