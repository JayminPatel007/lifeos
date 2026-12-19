CREATE TABLE life_aspirations (
    id uuid PRIMARY KEY,
    title text NOT NULL,
    why text NOT NULL,
    activity text NOT NULL CHECK (activity IN ('active', 'inactive')),
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE goals (
    id uuid PRIMARY KEY,
    aspiration_id uuid NOT NULL REFERENCES life_aspirations (id),
    title text NOT NULL,
    target date NOT NULL,
    status text NOT NULL CHECK (status IN ('not_started', 'active', 'completed', 'dropped')),
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE projects (
    id uuid PRIMARY KEY,
    goal_id uuid NOT NULL REFERENCES goals (id),
    title text NOT NULL,
    target date NOT NULL,
    status text NOT NULL CHECK (status IN ('planned', 'active', 'on_hold', 'completed')),
    created_at timestamptz NOT NULL DEFAULT now()
);

-- The aspiration dashboard reads one aspiration's Goals, then their Projects.
CREATE INDEX goals_by_aspiration ON goals (aspiration_id);
CREATE INDEX projects_by_goal ON projects (goal_id);
