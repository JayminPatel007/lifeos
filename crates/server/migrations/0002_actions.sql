CREATE TABLE actions (
    id uuid PRIMARY KEY,
    title text NOT NULL,
    do_date date NOT NULL,
    priority text NOT NULL CHECK (
        priority IN ('urgent', 'scheduled', 'p1', 'p2', 'p3', 'p4', 'quick', 'reminder')
    ),
    -- NULL while the Action is open.
    completed_on date,
    created_at timestamptz NOT NULL DEFAULT now()
);

-- The Focus Zone reads open Actions up to today and Actions completed today.
CREATE INDEX actions_open_by_do_date ON actions (do_date) WHERE completed_on IS NULL;
CREATE INDEX actions_by_completed_on ON actions (completed_on) WHERE completed_on IS NOT NULL;
