-- One review per DuoCycle that is over. A DuoCycle with no row reads as an
-- empty open review at version 0, as a weekly review does. A review keeps its
-- DuoCycle from being removed.
CREATE TABLE duo_cycle_reviews (
    cycle_id uuid PRIMARY KEY REFERENCES duo_cycles (id) ON DELETE RESTRICT,
    notes text NOT NULL,
    completed boolean NOT NULL,
    version bigint NOT NULL CHECK (version >= 1)
);
