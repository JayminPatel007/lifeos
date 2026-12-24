-- The day that a Goal which is not started becomes Active by itself, and the
-- day before which a Routine brings nothing, or NULL for none, as for every
-- Goal and Routine stored before this.
ALTER TABLE goals ADD COLUMN starts_on date,
    ADD CONSTRAINT goals_start_by_their_target CHECK (starts_on <= target);
ALTER TABLE routines ADD COLUMN starts_on date;
