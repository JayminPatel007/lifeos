-- One annual review per calendar year. A year with no row reads as an empty
-- open review at version 0, so a row exists only after a save that changed
-- something, and the first save is an INSERT that skips a row another save
-- just stored. The roll-up is computed on read, never stored.
CREATE TABLE annual_reviews (
    year integer PRIMARY KEY CHECK (year BETWEEN 1 AND 9999),
    highlights text NOT NULL CHECK (char_length(highlights) <= 10000),
    lessons text NOT NULL CHECK (char_length(lessons) <= 10000),
    next_focus text NOT NULL CHECK (char_length(next_focus) <= 10000),
    completed boolean NOT NULL,
    version bigint NOT NULL CHECK (version >= 1)
);

