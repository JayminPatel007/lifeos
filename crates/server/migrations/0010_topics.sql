-- The server writes `title_key` from the title with case ignored. Its
-- unique constraint keeps two Topics from sharing a title, however the
-- creates and updates interleave.
CREATE TABLE topics (
    id uuid PRIMARY KEY,
    title text NOT NULL,
    title_key text NOT NULL,
    description text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT topics_title_taken UNIQUE (title_key)
);

-- The Topics of an Action and of a Goal, one table per kind so that each
-- link has real foreign keys. A link belongs to its Action or Goal, so it
-- goes with it. No feature deletes a Topic, and RESTRICT makes a future
-- delete decide what happens to its links. The domain allows at most five
-- per Action or Goal, and a save replaces them all with the row locked.
CREATE TABLE action_topics (
    action_id uuid NOT NULL REFERENCES actions (id) ON DELETE CASCADE,
    topic_id uuid NOT NULL REFERENCES topics (id) ON DELETE RESTRICT,
    PRIMARY KEY (action_id, topic_id)
);

CREATE TABLE goal_topics (
    goal_id uuid NOT NULL REFERENCES goals (id) ON DELETE CASCADE,
    topic_id uuid NOT NULL REFERENCES topics (id) ON DELETE RESTRICT,
    PRIMARY KEY (goal_id, topic_id)
);

-- The Topic page reads the links of one Topic.
CREATE INDEX action_topics_by_topic ON action_topics (topic_id);
CREATE INDEX goal_topics_by_topic ON goal_topics (topic_id);
