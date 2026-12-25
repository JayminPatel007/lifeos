-- The day a Goal was dropped, or NULL for one that is not, and for one that
-- was dropped before this column was here.
ALTER TABLE goals ADD COLUMN dropped_on date,
    ADD CONSTRAINT goals_dropped_on_a_day CHECK (dropped_on IS NULL OR status = 'dropped');
