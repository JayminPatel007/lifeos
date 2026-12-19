-- One weekly review per week, named by its Monday. A week with no row reads
-- as an empty open review at version 0, so a row exists only after a save
-- that changed something, and the first save is an INSERT that skips a row
-- another save just stored. The roll-up is computed on read, never stored.
--
-- Done steps are stored by name, not by position, so reordering or adding
-- a step never changes what a stored row means.
CREATE TABLE weekly_reviews (
    week date PRIMARY KEY CHECK (extract(isodow FROM week) = 1),
    done_steps text[] NOT NULL CHECK (
        done_steps <@ ARRAY[
            'pillars', 'aspirations_without_goal', 'stalled_projects',
            'duo_cycle_priorities', 'plan_next_week'
        ]::text[]
    ),
    notes text NOT NULL,
    completed boolean NOT NULL,
    version bigint NOT NULL CHECK (version >= 1)
);
