-- A DuoCycle covers the 56 days from its Monday start. The exclusion
-- constraint refuses a row whose days overlap a stored row's, so of two
-- racing creates the second waits for the first and then fails. Its GiST
-- index also finds the cycle that holds a day.
CREATE TABLE duo_cycles (
    id uuid PRIMARY KEY,
    start_date date NOT NULL CHECK (extract(isodow FROM start_date) = 1),
    version bigint NOT NULL CHECK (version >= 1),
    created_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT duo_cycles_no_overlap
        EXCLUDE USING gist (daterange(start_date, start_date + 56) WITH &&)
);

-- A save replaces every priority of its cycle. The Goal key makes a
-- priority that names no Goal fail inside the save's transaction.
CREATE TABLE duo_priorities (
    cycle_id uuid NOT NULL REFERENCES duo_cycles (id) ON DELETE CASCADE,
    position smallint NOT NULL CHECK (position BETWEEN 0 AND 2),
    title text NOT NULL,
    goal_id uuid REFERENCES goals (id) ON DELETE RESTRICT,
    achieved boolean NOT NULL,
    PRIMARY KEY (cycle_id, position)
);
