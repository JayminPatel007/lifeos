import { Action, ActionPanel, Form, useNavigation } from "@raycast/api";
import { FormValidation, useForm, usePromise } from "@raycast/utils";
import type { ReactNode } from "react";
import { dateOf, isoDate } from "./cli.ts";
import { titleProblem, WEEKDAYS, type Goal, type Project, type Routine } from "./lifeos.ts";
import { saveEdit, useCreate } from "./saving.ts";
import { lifeos, screenTitle } from "./screen.tsx";
import { label, monthDayText } from "./words.ts";

/** Edits `goal`, or creates one. */
export function GoalForm({
  goal,
  aspirationId,
  reload,
}: {
  goal?: Goal;
  aspirationId?: string;
  reload: () => void;
}) {
  const { pop } = useNavigation();
  const create = useCreate();
  const { data: aspirations, isLoading } = usePromise(lifeos.aspirations);
  const choices = aspirations?.ok ? aspirations.value : goal && [goal.aspiration];

  const { handleSubmit, itemProps } = useForm<{
    title: string;
    aspirationId: string;
    target: Date | null;
  }>({
    initialValues: {
      title: goal?.title ?? "",
      aspirationId: goal?.aspiration.id ?? aspirationId,
      target: goal && dateOf(goal.target),
    },
    validation: {
      title: titleProblem,
      aspirationId: FormValidation.Required,
      target: FormValidation.Required,
    },
    async onSubmit({ title, aspirationId, target }) {
      if (!target) return;
      const fields = { title: title.trim(), aspirationId, target: isoDate(target) };
      const saved = goal
        ? await saveEdit(
            title,
            { title: goal.title, aspirationId: goal.aspiration.id, target: goal.target },
            fields,
            (changes) => lifeos.editGoal(goal.id, changes),
          )
        : await create(title, (id) => lifeos.addGoal(id, fields));
      if (!saved) return;
      reload();
      pop();
    },
  });

  return (
    <EditForm
      thing="Goal"
      isNew={!goal}
      isLoading={isLoading}
      onSubmit={handleSubmit}
      problem={aspirations?.ok === false ? aspirations.error.message : undefined}
    >
      <Form.TextField title="Title" placeholder="Run a 10K" {...itemProps.title} />
      {/* It shows once its choices are there, so that it can start on the right one. */}
      {choices && (
        <Form.Dropdown title="Life Aspiration" {...itemProps.aspirationId}>
          {choices.map(({ id, title }) => (
            <Form.Dropdown.Item key={id} value={id} title={title} />
          ))}
        </Form.Dropdown>
      )}
      {choices?.length === 0 && (
        <Form.Description text="A Goal needs a Life Aspiration. Add the first one in the LifeOS app." />
      )}
      <Form.DatePicker title="Target" type={Form.DatePicker.Type.Date} {...itemProps.target} />
    </EditForm>
  );
}

/** Edits `project`, or creates one for the Goal. */
export function ProjectForm({
  goalId,
  project,
  reload,
}: {
  goalId: string;
  project?: Project;
  reload: () => void;
}) {
  const { pop } = useNavigation();
  const create = useCreate();

  const { handleSubmit, itemProps } = useForm<{ title: string; target: Date | null }>({
    initialValues: { title: project?.title ?? "", target: project && dateOf(project.target) },
    validation: { title: titleProblem, target: FormValidation.Required },
    async onSubmit({ title, target }) {
      if (!target) return;
      const fields = { title: title.trim(), target: isoDate(target) };
      const saved = project
        ? await saveEdit(
            title,
            { title: project.title, target: project.target },
            fields,
            (changes) => lifeos.editProject(project.id, changes),
          )
        : await create(title, (id) => lifeos.addProject(id, goalId, fields));
      if (!saved) return;
      reload();
      pop();
    },
  });

  return (
    <EditForm thing="Project" isNew={!project} onSubmit={handleSubmit}>
      <Form.TextField title="Title" placeholder="Build a base" {...itemProps.title} />
      <Form.DatePicker title="Target" type={Form.DatePicker.Type.Date} {...itemProps.target} />
    </EditForm>
  );
}

const MONTH_DAYS = Array.from({ length: 31 }, (_, index) => index + 1);

/** Edits `routine`, or creates one for the Goal. Without a Goal, the form asks for it. */
export function RoutineForm({
  goalId,
  routine,
  reload,
}: {
  goalId?: string;
  routine?: Routine;
  reload: () => void;
}) {
  const { pop } = useNavigation();
  const create = useCreate();
  const asksForGoal = !routine && !goalId;
  const { data: goals, isLoading } = usePromise(lifeos.goals, [], { execute: asksForGoal });
  const choices = goals?.ok
    ? goals.value.filter(({ status }) => status === "active" || status === "not-started")
    : undefined;

  const { handleSubmit, itemProps } = useForm<{
    title: string;
    goalId: string;
    monthDay: string;
    days: string[];
  }>({
    initialValues: {
      title: routine?.title ?? "",
      goalId,
      monthDay: routine?.month_day?.toString() ?? "",
      days: routine?.days ?? [],
    },
    validation: {
      title: titleProblem,
      goalId: (chosen) => (asksForGoal && !chosen ? "A Routine needs a Goal" : undefined),
    },
    async onSubmit({ title, goalId: chosen, monthDay, days }) {
      const fields = {
        title: title.trim(),
        when: monthDay
          ? { days: [], month_day: Number(monthDay) }
          : { days: WEEKDAYS.filter((day) => days.includes(day)), month_day: null },
      };
      const saved = routine
        ? await saveEdit(
            title,
            {
              title: routine.title,
              when: { days: routine.days, month_day: routine.month_day },
            },
            fields,
            (changes) => lifeos.editRoutine(routine.id, changes),
          )
        : await create(title, (id) => lifeos.addRoutine(id, goalId ?? chosen, fields));
      if (!saved) return;
      reload();
      pop();
    },
  });

  return (
    <EditForm
      thing="Routine"
      isNew={!routine}
      isLoading={isLoading}
      onSubmit={handleSubmit}
      problem={goals?.ok === false ? goals.error.message : undefined}
    >
      <Form.TextField title="Title" placeholder="Morning run" {...itemProps.title} />
      {choices && (
        <Form.Dropdown title="Goal" {...itemProps.goalId}>
          {choices.map(({ id, title, aspiration }) => (
            <Form.Dropdown.Item
              key={id}
              value={id}
              title={title}
              keywords={aspiration.title.split(/\s+/)}
            />
          ))}
        </Form.Dropdown>
      )}
      {choices?.length === 0 && (
        <Form.Description text="A Routine needs an open Goal. Create one in Goals and Projects." />
      )}
      <Form.Dropdown
        title="Every Month"
        info="It comes on today's list by itself on this day. A month without it has it on its last day."
        {...itemProps.monthDay}
      >
        <Form.Dropdown.Item value="" title="No, on days of the week" />
        {MONTH_DAYS.map((day) => (
          <Form.Dropdown.Item key={day} value={String(day)} title={monthDayText(day)} />
        ))}
      </Form.Dropdown>
      {!itemProps.monthDay.value && (
        <Form.TagPicker
          title="Days"
          info="It comes on today's list by itself on these days. With none, you add it by hand."
          {...itemProps.days}
        >
          {WEEKDAYS.map((day) => (
            <Form.TagPicker.Item key={day} value={day} title={label(day)} />
          ))}
        </Form.TagPicker>
      )}
    </EditForm>
  );
}

/** `problem` says why a choice is missing. */
function EditForm<Values extends Form.Values>({
  thing,
  isNew,
  isLoading,
  problem,
  onSubmit,
  children,
}: {
  thing: string;
  isNew: boolean;
  isLoading?: boolean;
  problem?: string;
  onSubmit: (values: Values) => void | boolean | Promise<void | boolean>;
  children: ReactNode;
}) {
  const title = isNew ? `Create ${thing}` : `Edit ${thing}`;
  return (
    <Form
      isLoading={isLoading}
      navigationTitle={screenTitle(title)}
      actions={
        <ActionPanel>
          <Action.SubmitForm title={isNew ? title : "Save"} onSubmit={onSubmit} />
        </ActionPanel>
      }
    >
      {children}
      {problem && <Form.Description title="Cannot Load" text={problem} />}
    </Form>
  );
}
