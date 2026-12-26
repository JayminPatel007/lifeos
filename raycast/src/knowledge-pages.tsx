/** The pages of a NeuroBit, a Person, a Topic, a Life Aspiration, and a reflection or a review. Each reads itself, and opens what it links to. */

import { Action, ActionPanel, Detail, Icon } from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { dateInWords } from "./dates.ts";
import { NeuroBitActions, PersonActions } from "./knowledge-actions.tsx";
import { GoalScreen } from "./goal.tsx";
import {
  aspirationMarkdown,
  entryMarkdown,
  KIND_TITLES,
  markOf,
  neurobitMarkdown,
  personMarkdown,
  STAGE_TITLES,
  topicMarkdown,
} from "./knowledge-model.ts";
import { all, type Notable, type SearchHit, type Titled } from "./lifeos.ts";
import { FailedDetail, lifeos, Reload, screenTitle } from "./screen.tsx";
import { label } from "./words.ts";

async function readEntry({ kind, id }: SearchHit) {
  if (kind === "annual-review") return lifeos.annualReview(id);
  if (kind === "duo-cycle-review") return lifeos.duoCycleNotes(id);
  return kind === "weekly-review" ? lifeos.reviewNotes(id) : lifeos.reflection(id);
}

/** A reflection or a review that a search found, to read. */
export function EntryPage({ found }: { found: SearchHit }) {
  const { data: answer, isLoading, revalidate } = usePromise(readEntry, [found]);
  const { title } = found;

  if (answer?.ok === false) {
    return (
      <FailedDetail
        screen={title}
        error={answer.error}
        cannot={`Cannot show the ${title.toLowerCase()}`}
        reload={revalidate}
      />
    );
  }
  return (
    <Detail
      isLoading={isLoading}
      navigationTitle={screenTitle(title)}
      markdown={answer && entryMarkdown(found, answer.value)}
      actions={
        <ActionPanel>
          <Reload reload={revalidate} />
        </ActionPanel>
      }
    />
  );
}

export function NeuroBitPage({ id }: { id: string }) {
  const {
    data: page,
    isLoading,
    revalidate,
  } = usePromise((id: string) => all(lifeos.neurobit(id), lifeos.notables()), [id]);

  if (page?.ok === false) {
    return (
      <FailedDetail
        screen="NeuroBit"
        error={page.error}
        cannot="Cannot show the NeuroBit"
        reload={revalidate}
      />
    );
  }
  if (!page) return <Detail isLoading={isLoading} navigationTitle={screenTitle("NeuroBit")} />;

  const [neurobit, notables] = page.value;
  const { kind, stage, rating, url, topics } = neurobit;
  const mark = markOf(notables, "neurobit", id);
  return (
    <Detail
      isLoading={isLoading}
      navigationTitle={screenTitle("NeuroBit")}
      markdown={neurobitMarkdown(neurobit)}
      metadata={
        <Detail.Metadata>
          <Detail.Metadata.Label title="Kind" text={KIND_TITLES[kind]} />
          {stage && <Detail.Metadata.Label title="Stage" text={STAGE_TITLES[stage]} />}
          {rating !== null && <Detail.Metadata.Label title="Rating" text={`${rating} of 5`} />}
          {url && <Detail.Metadata.Link title="URL" text={url} target={url} />}
          <Topics topics={topics} />
          <NotableMark mark={mark} />
        </Detail.Metadata>
      }
      actions={
        <ActionPanel>
          <NeuroBitActions neurobit={neurobit} mark={mark} onChange={revalidate} />
          <OpenTopics topics={topics} />
          <Reload reload={revalidate} />
        </ActionPanel>
      }
    />
  );
}

export function PersonPage({ id }: { id: string }) {
  const {
    data: page,
    isLoading,
    revalidate,
  } = usePromise((id: string) => all(lifeos.person(id), lifeos.notables()), [id]);

  if (page?.ok === false) {
    return (
      <FailedDetail
        screen="Person"
        error={page.error}
        cannot="Cannot show the Person"
        reload={revalidate}
      />
    );
  }
  if (!page) return <Detail isLoading={isLoading} navigationTitle={screenTitle("Person")} />;

  const [{ person, interactions }, notables] = page.value;
  const mark = markOf(notables, "person", id);
  return (
    <Detail
      isLoading={isLoading}
      navigationTitle={screenTitle("Person")}
      markdown={personMarkdown({ person, interactions })}
      metadata={
        <Detail.Metadata>
          <Detail.Metadata.Label title="Interactions" text={String(interactions.length)} />
          <Topics topics={person.topics} />
          <NotableMark mark={mark} />
        </Detail.Metadata>
      }
      actions={
        <ActionPanel>
          <PersonActions person={person} mark={mark} onChange={revalidate} />
          <OpenTopics topics={person.topics} />
          <Reload reload={revalidate} />
        </ActionPanel>
      }
    />
  );
}

export function TopicPage({ id }: { id: string }) {
  const { data: page, isLoading, revalidate } = usePromise(lifeos.topic, [id]);

  if (page?.ok === false) {
    return (
      <FailedDetail
        screen="Topic"
        error={page.error}
        cannot="Cannot show the Topic"
        reload={revalidate}
      />
    );
  }
  if (!page) return <Detail isLoading={isLoading} navigationTitle={screenTitle("Topic")} />;

  const { neurobits, people } = page.value;
  return (
    <Detail
      isLoading={isLoading}
      navigationTitle={screenTitle("Topic")}
      markdown={topicMarkdown(page.value)}
      actions={
        <ActionPanel>
          {neurobits.length > 0 && (
            <ActionPanel.Submenu title="Open NeuroBit" icon={Icon.Book}>
              {neurobits.map(({ id, title }) => (
                <Action.Push
                  key={id}
                  title={title}
                  target={<NeuroBitPage id={id} />}
                  onPop={revalidate}
                />
              ))}
            </ActionPanel.Submenu>
          )}
          {people.length > 0 && (
            <ActionPanel.Submenu title="Open Person" icon={Icon.Person}>
              {people.map(({ id, name }) => (
                <Action.Push
                  key={id}
                  title={name}
                  target={<PersonPage id={id} />}
                  onPop={revalidate}
                />
              ))}
            </ActionPanel.Submenu>
          )}
          <Reload reload={revalidate} />
        </ActionPanel>
      }
    />
  );
}

/** To read, with a way to each of its Goals. */
export function AspirationPage({ id }: { id: string }) {
  const { data: page, isLoading, revalidate } = usePromise(lifeos.aspiration, [id]);

  if (page?.ok === false) {
    return (
      <FailedDetail
        screen="Life Aspiration"
        error={page.error}
        cannot="Cannot show the Life Aspiration"
        reload={revalidate}
      />
    );
  }
  if (!page)
    return <Detail isLoading={isLoading} navigationTitle={screenTitle("Life Aspiration")} />;

  const { activity, goals } = page.value;
  return (
    <Detail
      isLoading={isLoading}
      navigationTitle={screenTitle("Life Aspiration")}
      markdown={aspirationMarkdown(page.value)}
      metadata={
        <Detail.Metadata>
          <Detail.Metadata.Label title="Status" text={label(activity)} />
        </Detail.Metadata>
      }
      actions={
        <ActionPanel>
          {goals.length > 0 && (
            <ActionPanel.Submenu title="Open Goal" icon={Icon.BullsEye}>
              {goals.map(({ id, title }) => (
                <Action.Push
                  key={id}
                  title={title}
                  target={<GoalScreen id={id} title={title} reloadGoals={revalidate} />}
                />
              ))}
            </ActionPanel.Submenu>
          )}
          <Reload reload={revalidate} />
        </ActionPanel>
      }
    />
  );
}

function Topics({ topics }: { topics: Titled[] }) {
  return topics.length > 0 ? (
    <Detail.Metadata.TagList title="Topics">
      {topics.map(({ id, title }) => (
        <Detail.Metadata.TagList.Item key={id} text={title} />
      ))}
    </Detail.Metadata.TagList>
  ) : null;
}

function NotableMark({ mark }: { mark: Notable | undefined }) {
  return mark ? (
    <Detail.Metadata.Label
      title="Notable"
      text={[dateInWords(mark.marked_on), mark.note].filter(Boolean).join(". ")}
    />
  ) : null;
}

function OpenTopics({ topics }: { topics: Titled[] }) {
  return topics.length > 0 ? (
    <ActionPanel.Submenu title="Open Topic" icon={Icon.Hashtag}>
      {topics.map(({ id, title }) => (
        <Action.Push key={id} title={title} target={<TopicPage id={id} />} />
      ))}
    </ActionPanel.Submenu>
  ) : null;
}
