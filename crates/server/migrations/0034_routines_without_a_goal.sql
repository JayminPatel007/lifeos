-- A Routine can serve no Goal, such as a chore. Its Actions are upkeep, as those
-- without a Project are. Every stored Routine keeps its Goal.
ALTER TABLE routines ALTER COLUMN goal_id DROP NOT NULL;
