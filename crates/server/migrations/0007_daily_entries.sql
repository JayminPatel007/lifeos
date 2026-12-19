-- One daily entry per date. A date with no row reads as an empty entry at
-- version 0, so a row exists only after a save that changed something, and
-- the first save is an INSERT that skips a row another save just stored.
CREATE TABLE daily_entries (
    date date PRIMARY KEY,
    reflection text NOT NULL,
    version bigint NOT NULL CHECK (version >= 1)
);

-- Lets a star name an Action together with its Do Date.
ALTER TABLE actions ADD CONSTRAINT actions_id_do_date UNIQUE (id, do_date);

-- The success Actions of a daily entry, 1 to 3 in star order. The foreign
-- key names the Action and its Do Date, so a star on a day the Action is not
-- on cannot be stored, and moving a starred Action fails until its star is
-- removed. No feature deletes an Action, so nothing cascades.
CREATE TABLE daily_entry_stars (
    date date NOT NULL REFERENCES daily_entries (date),
    action_id uuid NOT NULL,
    position smallint NOT NULL CHECK (position BETWEEN 1 AND 3),
    PRIMARY KEY (date, action_id),
    UNIQUE (date, position),
    CONSTRAINT daily_entry_stars_action_on_day
        FOREIGN KEY (action_id, date) REFERENCES actions (id, do_date)
);
