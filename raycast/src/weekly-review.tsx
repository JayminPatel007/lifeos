import {
  Action,
  ActionPanel,
  confirmAlert,
  Detail,
  Icon,
  Keyboard,
  List,
  useNavigation,
} from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { useState } from "react";
import { AddActionForm } from "./add-action.tsx";
import { dateInWords, dayInWords, weeksBefore } from "./dates.ts";
import { EditText } from "./edit-text.tsx";
import { GoalForm } from "./goal-forms.tsx";
import type { ReviewedWeek, ReviewStep, WeeklyReview as Review } from "./lifeos.ts";
import { plain } from "./plain.ts";
import { FailedList, lifeos, Reload, screenTitle } from "./screen.tsx";
import { change } from "./toasts.ts";
import {
  completeWarning,
  dayMarkdown,
  daySummary,
  STEP_TITLES,
  stepFinding,
  trackerSummary,
} from "./week.ts";

const SCREEN = "Weekly Review";

export default function WeeklyReview() {
  const [weeksAgo, setWeeksAgo] = useState(0);
  const {
    data: answer,
    isLoading,
    revalidate,
  } = usePromise(
    (weeks: number) => lifeos.weeklyReview(weeksBefore(new Date(), weeks)),
    [weeksAgo],
  );

  async function check(week: string, step: ReviewStep, done: boolean) {
    await change({
      title: STEP_TITLES[step],
      run: () => lifeos.checkStep(week, step, done),
      done: done ? "Checked off" : "Unchecked",
      failed: "Could not change it",
    });
    revalidate();
  }

  async function complete(review: Review) {
    const confirmed = await confirmAlert({
      title: "Complete this review?",
      message: completeWarning(review),
      primaryAction: { title: "Complete" },
    });
    if (!confirmed) return;
    await change({
      title: weekTitle(review.week),
      run: () => lifeos.completeReview(review),
      done: "Completed the review",
      failed: "Could not complete it",
    });
    revalidate();
  }

  async function reopen(review: Review) {
    const confirmed = await confirmAlert({
      title: "Reopen this review?",
      message: "You can change it again, and it no longer counts as complete.",
      primaryAction: { title: "Reopen" },
    });
    if (!confirmed) return;
    await change({
      title: weekTitle(review.week),
      run: () => lifeos.reopenReview(review),
      done: "Reopened the review",
      failed: "Could not reopen it",
    });
    revalidate();
  }

  const reviewActions = (review: Review) => (
    <>
      {review.completed ? (
        <Action
          title="Reopen Review"
          icon={Icon.LockUnlocked}
          shortcut={{ modifiers: ["cmd", "shift"], key: "return" }}
          onAction={() => reopen(review)}
        />
      ) : (
        <Action
          title="Complete Review"
          icon={Icon.CheckCircle}
          shortcut={{ modifiers: ["cmd", "shift"], key: "return" }}
          onAction={() => complete(review)}
        />
      )}
      <Reload reload={revalidate} />
    </>
  );

  const sections = ({ review, rollup }: ReviewedWeek) => {
    const { week, completed } = review;
    const actions = reviewActions(review);
    const editNotes = (
      <Action.Push
        title="Edit Notes"
        icon={Icon.Pencil}
        shortcut={Keyboard.Shortcut.Common.Edit}
        target={<EditNotes week={week} />}
        onPop={revalidate}
      />
    );
    return (
      <>
        <List.Section
          title={weekTitle(week)}
          subtitle={completed ? "Complete. Reopen it to change it" : undefined}
        >
          {review.steps.map(({ step, done }) => {
            const finding = stepFinding(step, rollup);
            return (
              <List.Item
                key={step}
                icon={done ? Icon.CheckCircle : Icon.Circle}
                title={STEP_TITLES[step]}
                accessories={finding ? [{ text: finding }] : []}
                actions={
                  <ActionPanel>
                    {!completed && (
                      <Action
                        title={done ? "Uncheck" : "Check off"}
                        icon={done ? Icon.Circle : Icon.CheckCircle}
                        onAction={() => check(week, step, !done)}
                      />
                    )}
                    {!completed && editNotes}
                    {actions}
                  </ActionPanel>
                }
              />
            );
          })}
          <List.Item
            icon={Icon.Pencil}
            title="Notes"
            subtitle={firstLine(review.notes) || "None yet"}
            actions={
              <ActionPanel>
                {completed ? (
                  <Action.Push
                    title="Show Notes"
                    icon={Icon.Eye}
                    target={
                      <ShowText title={SCREEN} markdown={plain(review.notes) || "No notes."} />
                    }
                  />
                ) : (
                  editNotes
                )}
                {actions}
              </ActionPanel>
            }
          />
        </List.Section>
        {rollup.asks_for_fixes && (
          <>
            <List.Section title="Life Aspirations with No Active Goal">
              {rollup.unserved_aspirations.map(({ id, title }) => (
                <List.Item
                  key={id}
                  icon={Icon.Compass}
                  title={title}
                  actions={
                    <ActionPanel>
                      <Action.Push
                        title="Create Goal"
                        icon={Icon.Plus}
                        target={<GoalForm aspirationId={id} reload={revalidate} />}
                      />
                      {actions}
                    </ActionPanel>
                  }
                />
              ))}
            </List.Section>
            <List.Section title="Projects with No Next Action">
              {rollup.projects_without_action.map((project) => (
                <List.Item
                  key={project.id}
                  icon={Icon.Folder}
                  title={project.title}
                  actions={
                    <ActionPanel>
                      <Action.Push
                        title="Add Action"
                        icon={Icon.Plus}
                        target={<AddActionForm project={project} />}
                        onPop={revalidate}
                      />
                      {actions}
                    </ActionPanel>
                  }
                />
              ))}
            </List.Section>
          </>
        )}
        <List.Section title="Days">
          {rollup.days.map((day) => (
            <List.Item
              key={day.date}
              icon={Icon.Calendar}
              title={dayInWords(day.date)}
              subtitle={firstLine(day.reflection)}
              accessories={[{ text: daySummary(day) }]}
              actions={
                <ActionPanel>
                  <Action.Push
                    title="Show Day"
                    icon={Icon.Eye}
                    target={<ShowText title={dayInWords(day.date)} markdown={dayMarkdown(day)} />}
                  />
                  {!completed && editNotes}
                  {actions}
                </ActionPanel>
              }
            />
          ))}
        </List.Section>
        <List.Section title="Trackers">
          {rollup.trackers.map((summary) => (
            <List.Item
              key={summary.tracker.id}
              icon={Icon.LineChart}
              title={summary.tracker.title}
              accessories={[{ text: trackerSummary(summary) }]}
              actions={
                <ActionPanel>
                  {!completed && editNotes}
                  {actions}
                </ActionPanel>
              }
            />
          ))}
        </List.Section>
      </>
    );
  };

  return (
    <List
      isLoading={isLoading}
      navigationTitle={screenTitle(SCREEN)}
      searchBarAccessory={
        <List.Dropdown
          tooltip="Week"
          onChange={(value) => setWeeksAgo(Number(value))}
          value={String(weeksAgo)}
        >
          <List.Dropdown.Item value="0" title="This Week" />
          <List.Dropdown.Item value="1" title="The Week Before" />
        </List.Dropdown>
      }
    >
      {answer?.ok === false && (
        <FailedList
          error={answer.error}
          cannot="Cannot show the weekly review"
          reload={revalidate}
        />
      )}
      {answer?.ok && sections(answer.value)}
    </List>
  );
}

const weekTitle = (week: string) => `Week of ${dateInWords(week)}`;

const firstLine = (text: string) => text.split("\n", 1)[0];

function ShowText({ title, markdown }: { title: string; markdown: string }) {
  return <Detail navigationTitle={screenTitle(title)} markdown={markdown} />;
}

/** Reads the notes again, so that it types over what is there now. */
function EditNotes({ week }: { week: string }) {
  const { pop } = useNavigation();
  return (
    <EditText
      screen={SCREEN}
      field="Notes"
      what={weekTitle(week)}
      textId={week}
      source={{
        read: () => lifeos.reviewNotes(week),
        write: (text, version) => lifeos.writeReviewNotes(week, text, version),
      }}
      onSaved={pop}
    />
  );
}
