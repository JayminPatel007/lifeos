import { z } from "zod";
import { longText, only, titled, type Answer, type Run } from "../cli.ts";
import { actionPlace } from "./actions.ts";

export const NEUROBIT_KINDS = ["media", "note", "document"] as const;
export const MEDIA_STAGES = ["plan", "viewing", "completed"] as const;

const neurobitSummary = titled.extend({
  kind: z.enum(NEUROBIT_KINDS),
  /** Only Media has one. */
  stage: z.enum(MEDIA_STAGES).nullable(),
  rating: z.number().nullable(),
  url: z.string().nullable(),
});
const topics = z.array(titled);
const listedNeuroBit = neurobitSummary.extend({ topics });
const neurobit = listedNeuroBit.extend({ body: z.string(), version: z.number() });

const personSummary = z.object({
  id: z.string(),
  name: z.string(),
  last_interaction: z.string().nullable(),
});
const listedPerson = personSummary.extend({ topics });
const interaction = z.object({
  id: z.string(),
  /** The title is the Person's name. */
  person: titled,
  on: z.string(),
  note: z.string(),
  topics,
});
const personPage = z.object({
  person: z.object({ id: z.string(), name: z.string(), note: z.string(), topics }),
  interactions: z.array(interaction),
});

const listedTopic = titled.extend({
  goals: z.number(),
  actions: z.number(),
  neurobits: z.number(),
  people: z.number(),
});
const topicPage = z.object({
  topic: titled.extend({ description: z.string() }),
  goals: z.array(titled.extend({ status: z.string() })),
  open_actions: z.array(titled.extend({ do_date: z.string() })),
  recent_done: z.array(titled.extend({ completed_on: z.string().nullable() })),
  neurobits: z.array(neurobitSummary),
  people: z.array(personSummary),
  interactions: z.array(z.object({ person: titled, on: z.string() })),
});

const notable = z.object({
  /** The id of the mark, and not of the item. */
  id: z.string(),
  item: z.object({ kind: z.string(), id: z.string() }),
  marked_on: z.string(),
  note: z.string(),
});

const SEARCH_KINDS = [
  ...["topic", "neurobit", "person", "aspiration", "goal", "project", "action", "interaction"],
  ...["reflection", "weekly-review", "duo-cycle-review", "annual-review", "other"],
] as const;

/** The id of a reflection is its day, of a weekly review its Monday, of a DuoCycle review its first Monday, and of an annual one its year. */
const searchHit = titled.extend({
  /** An interaction has the Person's name as its title. A newer LifeOS may find other kinds. */
  kind: z.enum(SEARCH_KINDS).catch("other"),
  /** A line of its text, or empty. */
  excerpt: z.string(),
  person_id: z.string().nullable(),
  on: z.string().nullable(),
  /** Where an Action is, and `null` for anything else. */
  action: actionPlace.nullable().default(null),
  /** That of a Life Aspiration, a Goal, or a Project, and `null` for anything else. */
  status: z.string().nullable().default(null),
  /** The Goal of a Project, and `null` for anything else. */
  goal_id: z.string().nullable().default(null),
});

const oneNeuroBit = only("neurobit", neurobit);
const oneNotable = only("notable", notable);

export type NeuroBitKind = (typeof NEUROBIT_KINDS)[number];
export type MediaStage = (typeof MEDIA_STAGES)[number];
export type ListedNeuroBit = z.infer<typeof listedNeuroBit>;
export type NeuroBit = z.infer<typeof neurobit>;
export type ListedPerson = z.infer<typeof listedPerson>;
export type PersonPage = z.infer<typeof personPage>;
export type ListedTopic = z.infer<typeof listedTopic>;
export type TopicPage = z.infer<typeof topicPage>;
export type SearchHit = z.infer<typeof searchHit>;
export type Notable = z.infer<typeof notable>;
export type NotableKind = "neurobit" | "person";

export interface NewNeuroBit {
  id: string;
  title: string;
  kind: NeuroBitKind;
  url: string;
  body: string;
  topicIds: string[];
  /** Only for Media, which is otherwise in Plan. */
  stage?: MediaStage;
  /** Only for completed Media. */
  rating?: number;
}

export interface NewInteraction {
  /** The same id and fields, sent twice, add one interaction. */
  id: string;
  personId: string;
  /** A date such as `2027-01-11`. */
  on: string;
  note: string;
  topicIds: string[];
}

export interface NewNotable {
  id: string;
  kind: NotableKind;
  itemId: string;
  note: string;
}

const topicFlags = (ids: string[]) => ids.flatMap((id) => ["--topic", id]);

export function knowledgeCalls(run: Run) {
  return {
    neurobits: () => run(only("neurobits", z.array(listedNeuroBit)), ["neurobit", "list"]),
    neurobit: (id: string) => run(oneNeuroBit, ["neurobit", "show", id]),
    people: () => run(only("people", z.array(listedPerson)), ["person", "list"]),
    person: (id: string) => run(personPage, ["person", "show", id]),
    topics: () => run(only("topics", z.array(listedTopic)), ["topic", "list"]),
    topic: (id: string) => run(topicPage, ["topic", "show", id]),
    /** What has every word of `words` in its title or text, the best first. */
    search: (words: string) => run(only("hits", z.array(searchHit)), ["search", "--", words]),
    notables: () => run(only("notables", z.array(notable)), ["notable", "list"]),

    /**
     * The server takes a repeat with the same id and kind for the same one, and
     * keeps the fields of the first. Other fields are a conflict here, so that
     * nobody loses what they changed between two tries.
     */
    async addNeuroBit(sent: NewNeuroBit): Promise<Answer<NeuroBit>> {
      const { args, stdin } = longText("body", sent.body);
      const added = await run(
        oneNeuroBit,
        [
          ...["neurobit", "create", "--id", sent.id, "--kind", sent.kind],
          ...(sent.url.trim() ? [`--url=${sent.url.trim()}`] : []),
          ...(sent.stage ? ["--stage", sent.stage] : []),
          ...(sent.rating ? ["--rating", String(sent.rating)] : []),
          ...args,
          ...topicFlags(sent.topicIds),
          ...["--", sent.title],
        ],
        { stdin },
      );
      if (!added.ok || isAsSent(added.value, sent)) return added;
      const message = `An earlier try added “${added.value.title}”.`;
      return { ok: false, error: { kind: "refused", code: "conflict", message } };
    },
    setStage: (id: string, stage: MediaStage) => run(oneNeuroBit, ["neurobit", "stage", id, stage]),
    /** `null` clears the rating. */
    rate: (id: string, rating: number | null) =>
      run(oneNeuroBit, ["neurobit", "rate", id, rating === null ? "--no-rating" : String(rating)]),

    logInteraction: ({ id, personId, on, note, topicIds }: NewInteraction) => {
      const { args, stdin } = longText("note", note);
      return run(
        only("interaction", interaction),
        ["interaction", "add", personId, "--id", id, "--on", on, ...args, ...topicFlags(topicIds)],
        { stdin },
      );
    },

    /** A repeat with the same id marks once, and ends with the note of the last one. */
    async markNotable({ id, kind, itemId, note }: NewNotable): Promise<Answer<Notable>> {
      const marked = await run(oneNotable, [
        ...["notable", "mark", kind, itemId, "--id", id, `--note=${note}`],
      ]);
      if (!marked.ok || marked.value.note === note.trim()) return marked;
      return run(oneNotable, ["notable", "edit", id, `--note=${note}`]);
    },
    /** Takes the id of the mark. */
    unmarkNotable: (id: string) =>
      run(only("unmarked", notable.nullable()), ["notable", "unmark", id]),
  };
}

function isAsSent(stored: NeuroBit, sent: NewNeuroBit): boolean {
  const ids = (all: string[]) => [...all].sort().join();
  return (
    stored.title === sent.title.trim() &&
    (stored.url ?? "") === sent.url.trim() &&
    stored.body === sent.body.trim() &&
    stored.stage === (sent.stage ?? (sent.kind === "media" ? "plan" : null)) &&
    stored.rating === (sent.rating ?? null) &&
    ids(stored.topics.map((topic) => topic.id)) === ids(sent.topicIds)
  );
}
