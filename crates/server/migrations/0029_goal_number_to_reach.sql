-- The number that a Goal's Tracker has to reach, in hundredths as in
-- tracker_entries, or NULL for none, as for every Goal stored before this.
ALTER TABLE goals ADD COLUMN reach_hundredths bigint
    CHECK (abs(reach_hundredths) <= 99999999999),
    ADD CONSTRAINT goals_reach_needs_a_tracker
    CHECK (reach_hundredths IS NULL OR tracker_id IS NOT NULL);
