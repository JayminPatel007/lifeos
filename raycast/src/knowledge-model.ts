import { dateInWords } from "./dates.ts";
import type {
  ActionPlace,
  AnnualReview,
  ListedAction,
  ListedNeuroBit,
  ListedPerson,
  ListedTopic,
  MediaStage,
  NeuroBit,
  NeuroBitKind,
  NewNeuroBit,
  Notable,
  NotableKind,
  PersonPage,
  SearchHit,
  ShownAspiration,
  TopicPage,
} from "./lifeos.ts";
import { plain } from "./plain.ts";
import { label } from "./words.ts";

export const KIND_TITLES: Record<NeuroBitKind, string> = {
  media: "Media",
  note: "Note",
  document: "Document",
};

export const STAGE_TITLES: Record<MediaStage, string> = {
  plan: "Plan",
  viewing: "Viewing",
  completed: "Completed",
};

/** The same table as the server's. Nothing goes back to Plan. */
const NEXT_STAGES: Record<MediaStage, MediaStage[]> = {
  plan: ["viewing", "completed"],
  viewing: ["completed"],
  completed: ["viewing"],
};

type Staged = Pick<ListedNeuroBit, "stage">;

export function nextStages({ stage }: Staged): MediaStage[] {
  return stage === null ? [] : NEXT_STAGES[stage];
}

export function canRate({ stage }: Staged): boolean {
  return stage === "completed";
}

/** What the form sends of its stage and rating, which it keeps when they do not apply. */
export function mediaFields(
  kind: NeuroBitKind,
  stage: MediaStage,
  rating: string,
): Pick<NewNeuroBit, "stage" | "rating"> {
  if (kind !== "media") return {};
  return canRate({ stage }) && rating ? { stage, rating: Number(rating) } : { stage };
}

/** Why LifeOS would not take this as a URL. Blank means none. */
export function urlProblem(url = ""): string | undefined {
  const trimmed = url.trim();
  if (trimmed === "") return undefined;
  const isWeb = /^https?:\/\//i.test(trimmed) && URL.canParse(trimmed);
  return isWeb ? undefined : "A URL starts with http:// or https://";
}

export function markOf(
  notables: Notable[],
  kind: NotableKind,
  itemId: string,
): Notable | undefined {
  return notables.find(({ item }) => item.kind === kind && item.id === itemId);
}

export const FILTERS = {
  all: "All",
  neurobits: "NeuroBits",
  people: "People",
  topics: "Topics",
} as const;
export type Filter = keyof typeof FILTERS;

export interface Collections {
  neurobits: ListedNeuroBit[];
  people: ListedPerson[];
  topics: ListedTopic[];
}

export function filtered(collections: Collections, filter: Filter): Collections {
  if (filter === "all") return collections;
  return { neurobits: [], people: [], topics: [], [filter]: collections[filter] };
}

/** An Action that a search found. */
export type FoundAction = { id: string; title: string } & ActionPlace;

export interface Found extends Collections {
  aspirations: SearchHit[];
  /** Goals and Projects. */
  goals: SearchHit[];
  actions: (FoundAction & { excerpt: string })[];
  interactions: SearchHit[];
  /** Reflections and reviews. */
  entries: SearchHit[];
  /** The line of text that a search found, by id. */
  excerpts: Map<string, string>;
}

/**
 * The hits of a search in their order, and then what links to a Topic whose
 * title has the query.
 */
export function found(
  { neurobits, people, topics }: Collections,
  hits: SearchHit[],
  query: string,
): Found {
  const wanted = query.trim().toLowerCase();
  const isLinked = (item: { topics: { title: string }[] }) =>
    item.topics.some(({ title }) => title.toLowerCase().includes(wanted));
  const ofHits = <T extends { id: string }>(items: T[]) =>
    hits.flatMap(({ id }) => items.find((item) => item.id === id) ?? []);
  const withLinked = <T extends { id: string; topics: { title: string }[] }>(items: T[]) => [
    ...new Set([...ofHits(items), ...items.filter(isLinked)]),
  ];
  return {
    neurobits: withLinked(neurobits),
    people: withLinked(people),
    topics: ofHits(topics),
    aspirations: hits.filter(({ kind }) => kind === "aspiration"),
    goals: hits.filter(({ kind }) => kind === "goal" || kind === "project"),
    actions: hits.flatMap(({ id, title, excerpt, action }) =>
      action ? [{ id, title, excerpt, ...action }] : [],
    ),
    interactions: hits.filter(({ kind }) => kind === "interaction"),
    entries: hits.filter(({ kind }) => kind === "reflection" || kind.endsWith("-review")),
    excerpts: new Map(hits.map(({ id, excerpt }) => [id, excerpt])),
  };
}

/** The day of an Action, and whether it is over or waits. */
export function actionPlace({ state, ...action }: ActionPlace): string {
  const ended = action.completed_on ?? action.dropped_on;
  if (ended) return `${state === "done" ? "Done" : "Dropped"} ${dateInWords(ended)}`;
  return `${action.waiting_since ? "Waiting, " : ""}${dateInWords(action.do_date)}`;
}

/** The day, the week, the DuoCycle, or the year of a reflection or a review. */
export function entryPlace({ kind, id }: SearchHit): string {
  if (kind === "annual-review") return id;
  const from = { "weekly-review": "Week of ", "duo-cycle-review": "From " }[kind as string] ?? "";
  return `${from}${dateInWords(id)}`;
}

export function entryMarkdown(hit: SearchHit, written: { text: string } | AnnualReview): string {
  const parts =
    "text" in written
      ? [plain(written.text)]
      : [
          ...["## Highlights", plain(written.highlights) || "Nothing yet."],
          ...["## Lessons", plain(written.lessons) || "Nothing yet."],
          ...["## Focus for next year", plain(written.next_focus) || "Nothing yet."],
        ];
  return [`# ${plain(hit.title)}, ${entryPlace(hit)}`, ...parts].join("\n\n");
}

/** How much links to a Topic, without what nothing of links to it. */
export function linkCounts({ goals, actions, neurobits, people }: ListedTopic): string {
  return [
    counted(goals, "Goal", "Goals"),
    counted(actions, "Action", "Actions"),
    counted(neurobits, "NeuroBit", "NeuroBits"),
    counted(people, "Person", "People"),
  ]
    .filter(Boolean)
    .join(", ");
}

const counted = (count: number, one: string, many: string) =>
  count === 0 ? "" : `${count} ${count === 1 ? one : many}`;

export function actionMarkdown({ title, note }: ListedAction): string {
  return `# ${plain(title)}\n\n${plain(note) || "No note."}`;
}

export function neurobitMarkdown({ title, body }: NeuroBit): string {
  return `# ${plain(title)}\n\n${plain(body) || "No text."}`;
}

export function personMarkdown({ person, interactions }: PersonPage): string {
  const entries = interactions.map(({ on, note, topics }) => {
    const about = topics.length ? `\n\nAbout ${titles(topics)}` : "";
    return `### ${dateInWords(on)}\n\n${plain(note) || "No note."}${about}`;
  });
  return [
    `# ${plain(person.name)}`,
    plain(person.note) || "No note.",
    "## Interactions",
    ...(entries.length ? entries : ["None yet."]),
  ].join("\n\n");
}

export function aspirationMarkdown({ title, why, goals }: ShownAspiration): string {
  return [
    `# ${plain(title)}`,
    ...(why ? [plain(why)] : []),
    "## Goals",
    goals.map((goal) => `- ${plain(goal.title)} (${label(goal.status)})`).join("\n") || "None yet.",
  ].join("\n\n");
}

export function topicMarkdown({ topic, ...linked }: TopicPage): string {
  const sections: [string, string[]][] = [
    ["Goals", linked.goals.map(({ title, status }) => `${plain(title)} (${plain(status)})`)],
    ["Open Actions", linked.open_actions.map((a) => dated(a.title, a.do_date))],
    ["Done in the last 30 days", linked.recent_done.map((a) => dated(a.title, a.completed_on))],
    ["NeuroBits", linked.neurobits.map(({ title, kind }) => `${plain(title)} (${kind})`)],
    ["People", linked.people.map((person) => dated(person.name, person.last_interaction))],
    ["Interactions", linked.interactions.map(({ person, on }) => dated(person.title, on))],
  ];
  const linkedSections = sections
    .filter(([, lines]) => lines.length > 0)
    .map(([heading, lines]) => `## ${heading}\n\n${lines.map((line) => `- ${line}`).join("\n")}`);
  return [
    `# ${plain(topic.title)}`,
    ...(topic.description ? [plain(topic.description)] : []),
    ...(linkedSections.length ? linkedSections : ["Nothing links to it."]),
  ].join("\n\n");
}

const dated = (title: string, day: string | null) =>
  day === null ? plain(title) : `${plain(title)}, ${dateInWords(day)}`;

const titles = (topics: { title: string }[]) => topics.map(({ title }) => plain(title)).join(", ");
