import { Action, ActionPanel, Icon, List } from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { useState } from "react";
import { ActionPage } from "./action-page.tsx";
import { dateInWords } from "./dates.ts";
import { GoalScreen, statusAccessory } from "./goal.tsx";
import { NeuroBitActions, PersonActions } from "./knowledge-actions.tsx";
import {
  actionPlace,
  entryPlace,
  FILTERS,
  filtered,
  found,
  KIND_TITLES,
  linkCounts,
  markOf,
  STAGE_TITLES,
  type Filter,
  type Found,
} from "./knowledge-model.ts";
import {
  AspirationPage,
  EntryPage,
  NeuroBitPage,
  PersonPage,
  TopicPage,
} from "./knowledge-pages.tsx";
import {
  all,
  type ListedNeuroBit,
  type ListedPerson,
  type ListedTopic,
  type ActionPlace,
  type NeuroBitKind,
  type Notable,
  type SearchHit,
  type Titled,
} from "./lifeos.ts";
import { EmptyActions, FailedList, lifeos, Reload, screenTitle } from "./screen.tsx";

const KIND_ICONS: Record<NeuroBitKind, Icon> = {
  media: Icon.Video,
  note: Icon.Pencil,
  document: Icon.Document,
};

const ACTION_ICONS: Record<ActionPlace["state"], Icon> = {
  open: Icon.Circle,
  done: Icon.CheckCircle,
  dropped: Icon.XMarkCircle,
};

const readEverything = () =>
  all(lifeos.neurobits(), lifeos.people(), lifeos.topics(), lifeos.notables());

/** With no words, there is nothing to look for, and the screen lists everything. */
async function search(query: string) {
  const hits = query.trim() ? await lifeos.search(query.trim()) : undefined;
  return { query, hits };
}

const titlesOf = (topics: Titled[]) => topics.map(({ title }) => title);

export default function SearchKnowledge() {
  const [filter, setFilter] = useState<Filter>("all");
  const [query, setQuery] = useState("");
  const everything = usePromise(readEverything);
  // It keeps the last hits until the next ones are there.
  const searched = usePromise(search, [query]);
  const answer = everything.data;

  function revalidate() {
    everything.revalidate();
    searched.revalidate();
  }
  const reload = <Reload reload={revalidate} />;

  const neurobitItem = (neurobit: ListedNeuroBit, notables: Notable[], excerpt?: string) => {
    const { id, title, kind, stage, rating, topics } = neurobit;
    const mark = markOf(notables, "neurobit", id);
    return (
      <List.Item
        key={id}
        icon={{ value: KIND_ICONS[kind], tooltip: KIND_TITLES[kind] }}
        title={title}
        subtitle={excerpt || titlesOf(topics).join(", ")}
        accessories={[
          ...notableAccessory(mark),
          ...(rating === null
            ? []
            : [{ text: String(rating), icon: Icon.Star, tooltip: "Rating" }]),
          { tag: stage ? STAGE_TITLES[stage] : KIND_TITLES[kind] },
        ]}
        actions={
          <ActionPanel>
            <Action.Push
              title="Open NeuroBit"
              icon={Icon.Eye}
              target={<NeuroBitPage id={id} />}
              onPop={revalidate}
            />
            <NeuroBitActions neurobit={neurobit} mark={mark} onChange={revalidate} />
            {reload}
          </ActionPanel>
        }
      />
    );
  };

  const personItem = (person: ListedPerson, notables: Notable[], excerpt?: string) => {
    const { id, name, last_interaction, topics } = person;
    const mark = markOf(notables, "person", id);
    return (
      <List.Item
        key={id}
        icon={Icon.Person}
        title={name}
        subtitle={excerpt || titlesOf(topics).join(", ")}
        accessories={[
          ...notableAccessory(mark),
          ...(last_interaction
            ? [{ text: dateInWords(last_interaction), tooltip: "Last interaction" }]
            : []),
        ]}
        actions={
          <ActionPanel>
            <Action.Push
              title="Open Person"
              icon={Icon.Eye}
              target={<PersonPage id={id} />}
              onPop={revalidate}
            />
            <PersonActions person={person} mark={mark} onChange={revalidate} />
            {reload}
          </ActionPanel>
        }
      />
    );
  };

  const topicItem = (topic: ListedTopic, excerpt?: string) => (
    <List.Item
      key={topic.id}
      icon={Icon.Hashtag}
      title={topic.title}
      subtitle={excerpt}
      accessories={[{ text: linkCounts(topic) }]}
      actions={
        <ActionPanel>
          <Action.Push
            title="Open Topic"
            icon={Icon.Eye}
            target={<TopicPage id={topic.id} />}
            onPop={revalidate}
          />
          {reload}
        </ActionPanel>
      }
    />
  );

  const aspirationItem = ({ id, title, excerpt, status }: SearchHit) => (
    <List.Item
      key={id}
      icon={Icon.Compass}
      title={title}
      subtitle={excerpt}
      accessories={status ? [statusAccessory(status)] : []}
      actions={
        <ActionPanel>
          <Action.Push
            title="Open Life Aspiration"
            icon={Icon.Eye}
            target={<AspirationPage id={id} />}
            onPop={revalidate}
          />
          {reload}
        </ActionPanel>
      }
    />
  );

  /** A Project is on the screen of its Goal. */
  const goalItem = ({ kind, id, title, status, goal_id }: SearchHit) => (
    <List.Item
      key={id}
      icon={
        kind === "goal"
          ? { value: Icon.BullsEye, tooltip: "Goal" }
          : { value: Icon.Folder, tooltip: "Project" }
      }
      title={title}
      accessories={status ? [statusAccessory(status)] : []}
      actions={
        <ActionPanel>
          <Action.Push
            title={kind === "goal" ? "Open Goal" : "Open Goal of Project"}
            icon={Icon.ArrowRight}
            target={
              <GoalScreen
                id={goal_id ?? id}
                title={kind === "goal" ? title : "Goal"}
                reloadGoals={revalidate}
              />
            }
          />
          {reload}
        </ActionPanel>
      }
    />
  );

  const actionItem = (found: Found["actions"][number]) => (
    <List.Item
      key={found.id}
      icon={found.waiting_since ? Icon.Hourglass : ACTION_ICONS[found.state]}
      title={found.title}
      subtitle={found.excerpt}
      accessories={[{ text: actionPlace(found) }]}
      actions={
        <ActionPanel>
          <Action.Push
            title="Open Action"
            icon={Icon.Eye}
            target={<ActionPage found={found} />}
            onPop={revalidate}
          />
          {reload}
        </ActionPanel>
      }
    />
  );

  const interactionItem = ({ id, title, excerpt, person_id, on }: SearchHit) => (
    <List.Item
      key={id}
      icon={Icon.SpeechBubble}
      title={title}
      subtitle={excerpt}
      accessories={on ? [{ text: dateInWords(on) }] : []}
      actions={
        <ActionPanel>
          {person_id && (
            <Action.Push
              title="Open Person"
              icon={Icon.Eye}
              target={<PersonPage id={person_id} />}
              onPop={revalidate}
            />
          )}
          {reload}
        </ActionPanel>
      }
    />
  );

  const entryItem = (hit: SearchHit) => (
    <List.Item
      key={`${hit.kind} ${hit.id}`}
      icon={Icon.Paragraph}
      title={hit.title}
      subtitle={hit.excerpt}
      accessories={[{ text: entryPlace(hit) }]}
      actions={
        <ActionPanel>
          <Action.Push
            title={`Open ${hit.title}`}
            icon={Icon.Eye}
            target={<EntryPage found={hit} />}
          />
          {reload}
        </ActionPanel>
      }
    />
  );

  const sections = () => {
    if (!answer) return null;
    if (!answer.ok) {
      return <FailedList error={answer.error} cannot="Cannot show Knowledge" reload={revalidate} />;
    }
    const [neurobits, people, topics, notables] = answer.value;
    const { query = "", hits } = searched.data ?? {};
    if (hits?.ok === false) {
      return <FailedList error={hits.error} cannot="Cannot search" reload={revalidate} />;
    }
    const everyone = { neurobits, people, topics };
    const matches = hits && found(everyone, hits.value, query);
    const shown = filtered(matches ?? everyone, filter);
    const excerptOf = ({ id }: { id: string }) => matches?.excerpts.get(id);
    const talks = filter === "all" || filter === "people" ? (matches?.interactions ?? []) : [];
    return (
      <>
        <List.EmptyView
          title={filter === "all" ? "Nothing found" : `No ${FILTERS[filter]} found`}
          description="Add NeuroBit adds one. The LifeOS app adds People and Topics."
          actions={<EmptyActions reload={revalidate} />}
        />
        <List.Section title="NeuroBits">
          {shown.neurobits.map((neurobit) => neurobitItem(neurobit, notables, excerptOf(neurobit)))}
        </List.Section>
        <List.Section title="People">
          {shown.people.map((person) => personItem(person, notables, excerptOf(person)))}
        </List.Section>
        <List.Section title="Life Aspirations">
          {filter === "all" && matches?.aspirations.map(aspirationItem)}
        </List.Section>
        <List.Section title="Goals and Projects">
          {filter === "all" && matches?.goals.map(goalItem)}
        </List.Section>
        <List.Section title="Actions">
          {filter === "all" && matches?.actions.map(actionItem)}
        </List.Section>
        <List.Section title="Interactions">{talks.map(interactionItem)}</List.Section>
        <List.Section title="Topics">
          {shown.topics.map((topic) => topicItem(topic, excerptOf(topic)))}
        </List.Section>
        <List.Section title="Reflections and Reviews">
          {filter === "all" && matches?.entries.map(entryItem)}
        </List.Section>
      </>
    );
  };

  return (
    <List
      isLoading={everything.isLoading || searched.isLoading}
      filtering={false}
      throttle
      onSearchTextChange={setQuery}
      navigationTitle={screenTitle("Search Knowledge")}
      searchBarPlaceholder="Search Knowledge, Goals, Actions, and what you wrote"
      searchBarAccessory={
        <List.Dropdown
          tooltip="Kind"
          value={filter}
          onChange={(value) => setFilter(value as Filter)}
        >
          {Object.entries(FILTERS).map(([value, title]) => (
            <List.Dropdown.Item key={value} value={value} title={title} />
          ))}
        </List.Dropdown>
      }
    >
      {sections()}
    </List>
  );
}

const notableAccessory = (mark: Notable | undefined) =>
  mark ? [{ icon: Icon.Trophy, tooltip: mark.note ? `Notable: ${mark.note}` : "Notable" }] : [];
