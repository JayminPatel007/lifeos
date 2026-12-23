import { Action, ActionPanel, Form } from "@raycast/api";
import { FormValidation, useForm, usePromise } from "@raycast/utils";
import { PRIORITIES, titleProblem } from "./lifeos.ts";
import { useCreate } from "./saving.ts";
import { isDevelopment, lifeos, screenTitle } from "./screen.tsx";
import { label } from "./words.ts";

interface Values {
  title: string;
  doDate: Date | null;
  priority: string;
  projectId: string;
}

export default function AddAction() {
  const { data: projects, isLoading } = usePromise(lifeos.activeProjects);

  const create = useCreate();

  const { handleSubmit, itemProps, setValue, focus } = useForm<Values>({
    initialValues: { doDate: new Date(), priority: "p2" },
    validation: { title: titleProblem, doDate: FormValidation.Required },
    async onSubmit({ title, doDate, priority, projectId }) {
      if (!doDate) return;
      const added = await create(title, (id) =>
        lifeos.add({ id, title, doDate, priority, projectId }),
      );
      if (added) {
        setValue("title", "");
        focus("title");
      }
    },
  });

  return (
    <Form
      isLoading={isLoading}
      navigationTitle={screenTitle("Add Action")}
      actions={
        <ActionPanel>
          <Action.SubmitForm title="Add Action" onSubmit={handleSubmit} />
        </ActionPanel>
      }
    >
      {isDevelopment && (
        <Form.Description text="This adds to the development data, not to your own. Choose Production in the extension's settings." />
      )}
      <Form.TextField title="Title" placeholder="Buy milk" {...itemProps.title} />
      <Form.DatePicker title="Do Date" type={Form.DatePicker.Type.Date} {...itemProps.doDate} />
      <Form.Dropdown title="Priority" {...itemProps.priority}>
        {PRIORITIES.map((priority) => (
          <Form.Dropdown.Item key={priority} value={priority} title={label(priority)} />
        ))}
      </Form.Dropdown>
      <Form.Dropdown title="Project" {...itemProps.projectId}>
        <Form.Dropdown.Item value="" title="No Project" />
        {projects?.ok &&
          projects.value.map(({ id, title }) => (
            <Form.Dropdown.Item key={id} value={id} title={title} />
          ))}
      </Form.Dropdown>
      {projects?.ok === false && (
        <Form.Description title="No Projects" text={projects.error.message} />
      )}
    </Form>
  );
}
