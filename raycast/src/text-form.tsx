import { Action, ActionPanel, Form, useNavigation } from "@raycast/api";
import { useForm } from "@raycast/utils";
import { screenTitle } from "./screen.tsx";

/** A form with one line of text. It closes when `save` answers true. */
export function TextForm({
  name,
  field,
  value,
  placeholder,
  info,
  problem,
  save,
}: {
  name: string;
  field: string;
  value: string;
  placeholder?: string;
  info?: string;
  problem: (text?: string) => string | undefined;
  save: (text: string) => Promise<boolean>;
}) {
  const { pop } = useNavigation();
  const { handleSubmit, itemProps } = useForm<{ text: string }>({
    initialValues: { text: value },
    validation: { text: problem },
    async onSubmit({ text }) {
      if (await save(text.trim())) pop();
    },
  });

  return (
    <Form
      navigationTitle={screenTitle(name)}
      actions={
        <ActionPanel>
          <Action.SubmitForm title="Save" onSubmit={handleSubmit} />
        </ActionPanel>
      }
    >
      <Form.TextField title={field} placeholder={placeholder} info={info} {...itemProps.text} />
    </Form>
  );
}
