CREATE TABLE routines (
    id uuid PRIMARY KEY,
    goal_id uuid NOT NULL REFERENCES goals (id),
    title text NOT NULL,
    status text NOT NULL CHECK (status IN ('active', 'paused')),
    created_at timestamptz NOT NULL DEFAULT now()
);

-- The aspiration dashboard reads the Routines of one aspiration's Goals.
CREATE INDEX routines_by_goal ON routines (goal_id);

-- The Routine an Action belongs to, or NULL. RESTRICT for the same reason
-- as actions.project_id.
ALTER TABLE actions ADD COLUMN routine_id uuid REFERENCES routines (id) ON DELETE RESTRICT;

-- An Action belongs to at most one Project or Routine.
ALTER TABLE actions ADD CONSTRAINT actions_one_link
    CHECK (num_nonnulls(project_id, routine_id) <= 1);

-- One Action per Routine per day, so a retried or doubled Add today stores
-- one row. It also finds a Routine's Action on a day.
CREATE UNIQUE INDEX actions_one_per_routine_day ON actions (routine_id, do_date)
    WHERE routine_id IS NOT NULL;
