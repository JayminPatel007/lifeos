-- A NeuroBit is Media, a Note, or a Document. Only Media has a stage, and
-- only Completed Media may have a rating, so the CHECKs refuse a row the
-- domain could not build. A save replaces the whole row and its Topics at
-- the next version. An empty url means none.
CREATE TABLE neurobits (
    id uuid PRIMARY KEY,
    title text NOT NULL,
    kind text NOT NULL CHECK (kind IN ('media', 'note', 'document')),
    stage text CHECK (stage IN ('plan', 'viewing', 'completed')),
    rating smallint CHECK (rating BETWEEN 1 AND 5),
    url text NOT NULL,
    body text NOT NULL,
    version bigint NOT NULL CHECK (version >= 1),
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK ((kind = 'media') = (stage IS NOT NULL)),
    CHECK (rating IS NULL OR stage = 'completed')
);

-- The Topics of a NeuroBit, like `action_topics` and `goal_topics`.
CREATE TABLE neurobit_topics (
    neurobit_id uuid NOT NULL REFERENCES neurobits (id) ON DELETE CASCADE,
    topic_id uuid NOT NULL REFERENCES topics (id) ON DELETE RESTRICT,
    PRIMARY KEY (neurobit_id, topic_id)
);

-- The Topic page reads the links of one Topic.
CREATE INDEX neurobit_topics_by_topic ON neurobit_topics (topic_id);
