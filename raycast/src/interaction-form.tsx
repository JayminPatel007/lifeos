import { Action, ActionPanel, Form, Icon, useNavigation } from "@raycast/api";
import { FormValidation, useForm, usePromise } from "@raycast/utils";
import { isoDate } from "./cli.ts";
import { all } from "./lifeos.ts";
import { useCreate } from "./saving.ts";
import { DevelopmentNote, FailedFields, lifeos, Reload, screenTitle } from "./screen.tsx";
import { TopicPicker, topicsProblem } from "./topic-picker.tsx";

interface Values {
  personId: string;
  on: Date | null;
  note: string;
  topicIds: string[];
}

const readChoices = () => all(lifeos.people(), lifeos.topics());

/** With a `person`, the form is for them, and closes once it is added. */
export function InteractionForm({ person }: { person?: { id: string; name: string } }) {
  const { data: choices, isLoading, revalidate } = usePromise(readChoices);
  const [people, topics] = choices?.ok ? choices.value : [[], []];
  const { pop } = useNavigation();
  const create = useCreate();

  const { handleSubmit, itemProps, setValue, focus } = useForm<Values>({
    initialValues: { personId: person?.id ?? "", on: new Date(), note: "", topicIds: [] },
    validation: {
      personId: FormValidation.Required,
      on: FormValidation.Required,
      topicIds: topicsProblem,
    },
    async onSubmit({ personId, on, note, topicIds }) {
      if (!on) return;
      const name = (person ?? people.find(({ id }) => id === personId))?.name ?? "Interaction";
      const added = await create(name, (id) =>
        lifeos.logInteraction({ id, personId, on: isoDate(on), note, topicIds }),
      );
      if (!added) return;
      if (person) return pop();
      setValue("note", "");
      setValue("topicIds", []);
      focus("personId");
    },
  });

  return (
    <Form
      isLoading={isLoading}
      navigationTitle={screenTitle("Log Interaction")}
      actions={
        <ActionPanel>
          <Action.SubmitForm
            title="Log Interaction"
            icon={Icon.SpeechBubble}
            onSubmit={handleSubmit}
          />
          <Reload reload={revalidate} />
        </ActionPanel>
      }
    >
      <DevelopmentNote />
      {choices?.ok === false && (
        <FailedFields error={choices.error} cannot="Cannot list your People and Topics" />
      )}
      {person ? (
        <Form.Description title="Person" text={person.name} />
      ) : (
        <Form.Dropdown title="Person" {...itemProps.personId}>
          <Form.Dropdown.Item value="" title="Choose a Person" />
          {people.map(({ id, name }) => (
            <Form.Dropdown.Item key={id} value={id} title={name} />
          ))}
        </Form.Dropdown>
      )}
      {choices?.ok && people.length === 0 && (
        <Form.Description title="No People" text="Add a Person in the LifeOS app first." />
      )}
      <Form.DatePicker
        title="Day"
        type={Form.DatePicker.Type.Date}
        max={new Date()}
        {...itemProps.on}
      />
      <Form.TextArea
        title="Note"
        placeholder="Optional"
        info="You can change an interaction later, but not delete it."
        {...itemProps.note}
      />
      <TopicPicker topics={topics} {...itemProps.topicIds} />
    </Form>
  );
}
