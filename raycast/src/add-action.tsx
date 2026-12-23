import { Action, ActionPanel, Form, getPreferenceValues } from "@raycast/api";
import { FormValidation, useForm, usePromise } from "@raycast/utils";
import { randomUUID } from "node:crypto";
import { useRef } from "react";
import { fromPreferences, PRIORITIES, titleProblem, type LifeOsError } from "./lifeos.ts";
import { change } from "./toasts.ts";

const { lifeos, isDevelopment } = fromPreferences(getPreferenceValues<Preferences>());

interface Values {
  title: string;
  doDate: Date | null;
  priority: string;
  projectId: string;
}

export default function AddAction() {
  const { data: projects, isLoading } = usePromise(lifeos.activeProjects);

  // One id for one submission, so that a retry adds the Action once. It stays
  // when the fields change after a try with no answer: that try may have
  // landed, and a new id would then add a second Action and say nothing.
  const id = useRef(randomUUID());

  const { handleSubmit, itemProps, setValue, focus } = useForm<Values>({
    initialValues: { doDate: new Date(), priority: "p2" },
    validation: { title: titleProblem, doDate: FormValidation.Required },
    async onSubmit({ title, doDate, priority, projectId }) {
      if (!doDate) return;
      const added = await change({
        title,
        run: () => lifeos.add({ id: id.current, title, doDate, priority, projectId }),
        done: "Added",
        failed: "Could not add it",
        explain: explainAdd,
      });
      if (added.ok || isConflict(added.error)) id.current = randomUUID();
      if (added.ok) {
        setValue("title", "");
        focus("title");
      }
    },
  });

  return (
    <Form
      isLoading={isLoading}
      navigationTitle={isDevelopment ? "Add Action (Development Data)" : "Add Action"}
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
          <Form.Dropdown.Item
            key={priority}
            value={priority}
            title={priority.charAt(0).toUpperCase() + priority.slice(1)}
          />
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

function isConflict(error: LifeOsError): boolean {
  return error.kind === "refused" && error.code === "conflict";
}

function explainAdd(error: LifeOsError): string {
  if (error.kind === "unreachable") {
    return "No answer, so it may have landed. Submit again, and it is added once.";
  }
  if (isConflict(error)) {
    return "An earlier try was added. Submit again to add this one too.";
  }
  return error.message;
}
