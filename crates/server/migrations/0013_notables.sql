-- A Notable marks exactly one item, through one foreign key per kind, so a
-- mark never points at nothing. A mark has no meaning without its item, so
-- deleting the item deletes its mark instead of blocking the delete.
CREATE TABLE notables (
    id uuid PRIMARY KEY,
    action_id uuid REFERENCES actions (id) ON DELETE CASCADE,
    goal_id uuid REFERENCES goals (id) ON DELETE CASCADE,
    project_id uuid REFERENCES projects (id) ON DELETE CASCADE,
    neurobit_id uuid REFERENCES neurobits (id) ON DELETE CASCADE,
    person_id uuid REFERENCES people (id) ON DELETE CASCADE,
    marked_on date NOT NULL,
    note text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT notables_one_item
        CHECK (num_nonnulls(action_id, goal_id, project_id, neurobit_id, person_id) = 1),
    -- An item is Notable at most once, so two racing marks cannot both land.
    -- NULLs never collide, and each constraint's index also serves the
    -- cascade from its item.
    CONSTRAINT notables_one_per_action UNIQUE (action_id),
    CONSTRAINT notables_one_per_goal UNIQUE (goal_id),
    CONSTRAINT notables_one_per_project UNIQUE (project_id),
    CONSTRAINT notables_one_per_neurobit UNIQUE (neurobit_id),
    CONSTRAINT notables_one_per_person UNIQUE (person_id)
);

-- Remembrance reads one year's days, newest first, then the one marked
-- later first.
CREATE INDEX notables_by_day ON notables (marked_on DESC, id DESC);
