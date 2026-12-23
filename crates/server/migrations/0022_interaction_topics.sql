-- The Topics of an interaction, like `person_topics`. An interaction stored
-- before this has none, whatever Topics its Person has.
CREATE TABLE interaction_topics (
    interaction_id uuid NOT NULL REFERENCES interactions (id) ON DELETE CASCADE,
    topic_id uuid NOT NULL REFERENCES topics (id) ON DELETE RESTRICT,
    PRIMARY KEY (interaction_id, topic_id)
);

CREATE INDEX interaction_topics_by_topic ON interaction_topics (topic_id);
