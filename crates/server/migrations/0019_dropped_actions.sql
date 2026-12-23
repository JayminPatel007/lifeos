-- The day an Action was dropped, or NULL. Every Action stored before this
-- was open or done, and stays so.
ALTER TABLE actions ADD COLUMN dropped_on date;
ALTER TABLE actions ADD CONSTRAINT actions_one_end
    CHECK (num_nonnulls(completed_on, dropped_on) <= 1);

-- The day whose list the Action is on, as `Action::is_on` in the domain has
-- it. NULL once it was dropped before that day had passed. For every Action
-- stored before this, it is the Do Date.
ALTER TABLE actions ADD COLUMN on_day date
    GENERATED ALWAYS AS (CASE WHEN dropped_on <= do_date THEN NULL ELSE do_date END) STORED;

-- A star now names its Action together with that day. So a star on an Action
-- that was dropped that day cannot be stored, and dropping a starred Action
-- fails until its star is removed, as moving one already did. Every stored
-- star is on its Action's Do Date, so each one still holds.
ALTER TABLE daily_entry_stars DROP CONSTRAINT daily_entry_stars_action_on_day;
ALTER TABLE actions DROP CONSTRAINT actions_id_do_date;
ALTER TABLE actions ADD CONSTRAINT actions_id_on_day UNIQUE (id, on_day);
ALTER TABLE daily_entry_stars ADD CONSTRAINT daily_entry_stars_action_on_day
    FOREIGN KEY (action_id, date) REFERENCES actions (id, on_day);

-- One Action per Routine per day, not counting dropped ones, so that a
-- Routine can be added again on a day it was dropped.
DROP INDEX actions_one_per_routine_day;
CREATE UNIQUE INDEX actions_one_per_routine_day ON actions (routine_id, do_date)
    WHERE routine_id IS NOT NULL AND dropped_on IS NULL;

DROP INDEX actions_open_by_do_date;
CREATE INDEX actions_open_by_do_date ON actions (do_date)
    WHERE completed_on IS NULL AND dropped_on IS NULL;
CREATE INDEX actions_by_dropped_on ON actions (dropped_on) WHERE dropped_on IS NOT NULL;
