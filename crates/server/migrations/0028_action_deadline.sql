-- The last day on which doing the Action still counts, beside its Do Date. An
-- Action stored before this has none.
ALTER TABLE actions ADD COLUMN deadline date;
