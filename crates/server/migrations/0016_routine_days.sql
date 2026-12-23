-- The days of the week a Routine puts itself on the day's list, 1 for Monday
-- to 7 for Sunday. A Routine with none waits for Add today, as every Routine
-- did before this migration.
ALTER TABLE routines ADD COLUMN weekdays smallint[] NOT NULL DEFAULT '{}'
    CHECK (weekdays <@ ARRAY[1, 2, 3, 4, 5, 6, 7]::smallint[]);

-- The last day the Routine was put on the list, so that an Action moved to
-- another day does not come back.
ALTER TABLE routines ADD COLUMN planned_through date;
