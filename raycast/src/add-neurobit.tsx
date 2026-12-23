import { Action, ActionPanel, Form, Icon } from "@raycast/api";
import { useForm, usePromise } from "@raycast/utils";
import { canRate, KIND_TITLES, mediaFields, STAGE_TITLES, urlProblem } from "./knowledge-model.ts";
import {
  MEDIA_STAGES,
  NEUROBIT_KINDS,
  titleProblem,
  type MediaStage,
  type NeuroBitKind,
} from "./lifeos.ts";
import { useCreate } from "./saving.ts";
import { DevelopmentNote, FailedFields, lifeos, Reload, screenTitle } from "./screen.tsx";
import { TopicPicker, topicsProblem } from "./topic-picker.tsx";

const RATINGS = [5, 4, 3, 2, 1];

interface Values {
  title: string;
  kind: string;
  stage: string;
  /** Empty for none. */
  rating: string;
  url: string;
  body: string;
  topicIds: string[];
}

export default function AddNeuroBit() {
  const { data: topics, isLoading, revalidate } = usePromise(lifeos.topics);
  const create = useCreate();

  const { handleSubmit, itemProps, setValue, focus } = useForm<Values>({
    initialValues: {
      title: "",
      kind: "media",
      stage: "plan",
      rating: "",
      url: "",
      body: "",
      topicIds: [],
    },
    validation: { title: titleProblem, url: urlProblem, topicIds: topicsProblem },
    async onSubmit({ kind: rawKind, stage, rating, ...fields }) {
      const kind = rawKind as NeuroBitKind;
      const added = await create(fields.title, (id) =>
        lifeos.addNeuroBit({
          id,
          kind,
          ...fields,
          ...mediaFields(kind, stage as MediaStage, rating),
        }),
      );
      if (!added) return;
      setValue("title", "");
      setValue("stage", "plan");
      setValue("rating", "");
      setValue("url", "");
      setValue("body", "");
      setValue("topicIds", []);
      focus("title");
    },
  });

  const isMedia = itemProps.kind.value === "media";
  const isRatable = isMedia && canRate({ stage: itemProps.stage.value as MediaStage });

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
      <Form.Dropdown title="Kind" info="It never changes." {...itemProps.kind}>
        {NEUROBIT_KINDS.map((kind) => (
          <Form.Dropdown.Item key={kind} value={kind} title={KIND_TITLES[kind]} />
        ))}
      </Form.Dropdown>
      {isMedia && (
        <Form.Dropdown title="Stage" {...itemProps.stage}>
          {MEDIA_STAGES.map((stage) => (
            <Form.Dropdown.Item key={stage} value={stage} title={STAGE_TITLES[stage]} />
          ))}
        </Form.Dropdown>
      )}
      {isRatable && (
        <Form.Dropdown title="Rating" {...itemProps.rating}>
          <Form.Dropdown.Item value="" title="None" />
          {RATINGS.map((stars) => (
            <Form.Dropdown.Item key={stars} value={String(stars)} title={"★".repeat(stars)} />
          ))}
        </Form.Dropdown>
      )}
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
