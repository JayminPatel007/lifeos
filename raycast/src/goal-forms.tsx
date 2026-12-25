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
  const canStart = !goal || goal.status === "not-started";

  const { handleSubmit, itemProps } = useForm<{
    title: string;
    aspirationId: string;
    target: Date | null;
    starts: Date | null;
  }>({
    initialValues: {
      title: goal?.title ?? "",
      aspirationId: goal?.aspiration.id ?? aspirationId,
      target: goal && dateOf(goal.target),
      starts: goal?.starts_on ? dateOf(goal.starts_on) : null,
    },
    validation: {
      title: titleProblem,
      aspirationId: FormValidation.Required,
      target: FormValidation.Required,
    },
    async onSubmit({ title, aspirationId, target, starts }) {
      if (!target) return;
      const fields = {
        title: title.trim(),
        aspirationId,
        target: isoDate(target),
        // Without the field, the start of a Goal that has begun stays.
        starts: canStart ? starts && isoDate(starts) : goal.starts_on,
      };
      const saved = goal
        ? await saveEdit(
            title,
            {
              title: goal.title,
              aspirationId: goal.aspiration.id,
              target: goal.target,
              starts: goal.starts_on,
            },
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
      {canStart && (
        <Form.DatePicker
          title="Starts"
          info="It becomes active by itself on this day. Without one, you activate it."
          type={Form.DatePicker.Type.Date}
          {...itemProps.starts}
        />
      )}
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

/** Edits `routine`, or creates one for the Goal. Without a Goal, the form offers the open ones. */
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
    starts: Date | null;
  }>({
    initialValues: {
      title: routine?.title ?? "",
      goalId: goalId ?? "",
      monthDay: routine?.month_day?.toString() ?? "",
      days: routine?.days ?? [],
      starts: routine?.starts_on ? dateOf(routine.starts_on) : null,
    },
    validation: { title: titleProblem },
    async onSubmit({ title, goalId: chosen, monthDay, days, starts }) {
      const fields = {
        title: title.trim(),
        when: monthDay
          ? { days: [], month_day: Number(monthDay) }
          : { days: WEEKDAYS.filter((day) => days.includes(day)), month_day: null },
        starts: starts && isoDate(starts),
      };
      const saved = routine
        ? await saveEdit(
            title,
            {
              title: routine.title,
              when: { days: routine.days, month_day: routine.month_day },
              starts: routine.starts_on,
            },
            fields,
            (changes) => lifeos.editRoutine(routine.id, changes),
          )
        : await create(title, (id) => lifeos.addRoutine(id, chosen || undefined, fields));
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
      canSubmit={!asksForGoal || goals?.ok === true}
    >
      <Form.TextField title="Title" placeholder="Morning run" {...itemProps.title} />
      {choices && (
        <Form.Dropdown
          title="Goal"
          info="Without one, it is upkeep, such as a chore. This cannot change later."
          {...itemProps.goalId}
        >
          <Form.Dropdown.Item value="" title="No Goal" />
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
      <Form.DatePicker
        title="Starts"
        info="It brings nothing by itself before this day."
        type={Form.DatePicker.Type.Date}
        {...itemProps.starts}
      />
    </EditForm>
  );
}

/** `problem` says why a choice is missing. Without `canSubmit`, nothing is saved without that choice. */
function EditForm<Values extends Form.Values>({
  thing,
  isNew,
  isLoading,
  problem,
  canSubmit = true,
  onSubmit,
  children,
}: {
  thing: string;
  isNew: boolean;
  isLoading?: boolean;
  problem?: string;
  canSubmit?: boolean;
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
          {canSubmit && <Action.SubmitForm title={isNew ? title : "Save"} onSubmit={onSubmit} />}
        </ActionPanel>
      }
    >
      {children}
      {problem && <Form.Description title="Cannot Load" text={problem} />}
    </Form>
  );
}
