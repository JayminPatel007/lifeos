-- The days that passed with an Action still open on them, before it was moved
-- to another day. Each keeps the Action, as `Action::is_on` in the domain has
-- it. Moves from before this were not recorded, so no stored Action has one.
CREATE TABLE action_passed_days (
    action_id uuid NOT NULL REFERENCES actions (id),
    day date NOT NULL,
    PRIMARY KEY (action_id, day)
);
CREATE INDEX action_passed_days_by_day ON action_passed_days (day);

-- A star names its Action on the day it is on, or on a passed day. Exactly one
-- of the two generated columns is set, and its foreign key holds. Every stored
-- star is on its Action's day, so each one stays as it is.
ALTER TABLE daily_entry_stars ADD COLUMN has_passed boolean NOT NULL DEFAULT false;
ALTER TABLE daily_entry_stars ADD COLUMN on_day date
    GENERATED ALWAYS AS (CASE WHEN has_passed THEN NULL ELSE date END) STORED;
ALTER TABLE daily_entry_stars ADD COLUMN passed_day date
    GENERATED ALWAYS AS (CASE WHEN has_passed THEN date END) STORED;
ALTER TABLE daily_entry_stars DROP CONSTRAINT daily_entry_stars_action_on_day;
ALTER TABLE daily_entry_stars ADD CONSTRAINT daily_entry_stars_action_on_day
    FOREIGN KEY (action_id, on_day) REFERENCES actions (id, on_day);
ALTER TABLE daily_entry_stars ADD CONSTRAINT daily_entry_stars_action_passed_day
    FOREIGN KEY (action_id, passed_day) REFERENCES action_passed_days (action_id, day);

-- A past day also lists the Actions due on it that were done or dropped later.
CREATE INDEX actions_by_do_date ON actions (do_date);
