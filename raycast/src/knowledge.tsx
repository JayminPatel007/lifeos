import { Action, ActionPanel, Icon, List } from "@raycast/api";
import { usePromise } from "@raycast/utils";
import { useState } from "react";
import { dateInWords } from "./dates.ts";
import { NeuroBitActions, PersonActions } from "./knowledge-actions.tsx";
import {
  FILTERS,
  filtered,
  KIND_TITLES,
  linkCounts,
  markOf,
  STAGE_TITLES,
  type Filter,
} from "./knowledge-model.ts";
import { NeuroBitPage, PersonPage, TopicPage } from "./knowledge-pages.tsx";
import {
  all,
  type ListedNeuroBit,
  type ListedPerson,
  type ListedTopic,
  type NeuroBitKind,
  type Notable,
  type Titled,
} from "./lifeos.ts";
import { EmptyActions, FailedList, lifeos, Reload, screenTitle } from "./screen.tsx";

const KIND_ICONS: Record<NeuroBitKind, Icon> = {
  media: Icon.Video,
  note: Icon.Pencil,
  document: Icon.Document,
};

const readEverything = () =>
  all(lifeos.neurobits(), lifeos.people(), lifeos.topics(), lifeos.notables());

const titlesOf = (topics: Titled[]) => topics.map(({ title }) => title);

export default function SearchKnowledge() {
  const [filter, setFilter] = useState<Filter>("all");
  const { data: answer, isLoading, revalidate } = usePromise(readEverything);
  const reload = <Reload reload={revalidate} />;

  const neurobitItem = (neurobit: ListedNeuroBit, notables: Notable[]) => {
    const { id, title, kind, stage, rating, topics } = neurobit;
    const mark = markOf(notables, "neurobit", id);
    return (
      <List.Item
        key={id}
        icon={{ value: KIND_ICONS[kind], tooltip: KIND_TITLES[kind] }}
        title={title}
        subtitle={titlesOf(topics).join(", ")}
        keywords={titlesOf(topics)}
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

  const personItem = (person: ListedPerson, notables: Notable[]) => {
    const { id, name, last_interaction, topics } = person;
    const mark = markOf(notables, "person", id);
    return (
      <List.Item
        key={id}
        icon={Icon.Person}
        title={name}
        subtitle={titlesOf(topics).join(", ")}
        keywords={titlesOf(topics)}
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

  const topicItem = (topic: ListedTopic) => (
    <List.Item
      key={topic.id}
      icon={Icon.Hashtag}
      title={topic.title}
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

  const sections = () => {
    if (!answer) return null;
    if (!answer.ok) {
      return <FailedList error={answer.error} cannot="Cannot show Knowledge" reload={revalidate} />;
    }
    const [neurobits, people, topics, notables] = answer.value;
    const shown = filtered({ neurobits, people, topics }, filter);
    return (
      <>
        <List.EmptyView
          title={filter === "all" ? "Nothing found" : `No ${FILTERS[filter]} found`}
          description="Add NeuroBit adds one. The LifeOS app adds People and Topics."
          actions={<EmptyActions reload={revalidate} />}
        />
        <List.Section title="NeuroBits">
          {shown.neurobits.map((neurobit) => neurobitItem(neurobit, notables))}
        </List.Section>
        <List.Section title="People">
          {shown.people.map((person) => personItem(person, notables))}
        </List.Section>
        <List.Section title="Topics">{shown.topics.map(topicItem)}</List.Section>
      </>
    );
  };

  return (
    <List
      isLoading={isLoading}
      navigationTitle={screenTitle("Search Knowledge")}
      searchBarPlaceholder="Search NeuroBits, People, and Topics"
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
