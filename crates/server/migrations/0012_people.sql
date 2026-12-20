-- Names need not be unique. A save checks and moves `version` in one
-- UPDATE, which also locks the row while the Topics are replaced.
CREATE TABLE people (
    id uuid PRIMARY KEY,
    name text NOT NULL,
    note text NOT NULL,
    version bigint NOT NULL CHECK (version >= 1),
    created_at timestamptz NOT NULL DEFAULT now()
);

-- The Topics of a Person, like `goal_topics`.
CREATE TABLE person_topics (
    person_id uuid NOT NULL REFERENCES people (id) ON DELETE CASCADE,
    topic_id uuid NOT NULL REFERENCES topics (id) ON DELETE RESTRICT,
    PRIMARY KEY (person_id, topic_id)
);

CREATE INDEX person_topics_by_topic ON person_topics (topic_id);

-- An interaction is its own aggregate and is never deleted. No feature
-- deletes a Person, and RESTRICT makes a future delete decide what happens
-- to the history.
CREATE TABLE interactions (
    id uuid PRIMARY KEY,
    person_id uuid NOT NULL REFERENCES people (id) ON DELETE RESTRICT,
    on_date date NOT NULL,
    note text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

-- A person page reads one Person's history, and a list reads each
-- Person's newest date from the top of this index.
CREATE INDEX interactions_by_person ON interactions (person_id, on_date DESC);
