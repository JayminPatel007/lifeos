-- A Tracker is a Number with a unit and 0 to 2 decimal places, a Scale, or a
-- Yes/No. An archived Tracker has no position. Every change to the set of
-- Trackers locks this table, so changes take turns. The constraints back
-- the domain up however writes interleave: positions 0 to 7, each held by
-- one Tracker, allow at most eight active ones, and `name_key`, the name
-- with case ignored, is unique. A move rewrites several positions in one
-- transaction, so their uniqueness is checked at commit.
CREATE TABLE trackers (
    id uuid PRIMARY KEY,
    name text NOT NULL,
    name_key text NOT NULL,
    kind text NOT NULL CHECK (kind IN ('number', 'scale', 'yes_no')),
    unit text CHECK (char_length(unit) <= 12),
    decimals smallint CHECK (decimals BETWEEN 0 AND 2),
    position smallint CHECK (position BETWEEN 0 AND 7),
    version bigint NOT NULL CHECK (version >= 1),
    created_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT trackers_name_taken UNIQUE (name_key),
    CONSTRAINT trackers_position_taken UNIQUE (position) DEFERRABLE INITIALLY DEFERRED,
    -- The key that lets a value name its Tracker's kind.
    UNIQUE (id, kind),
    CHECK ((kind = 'number') = (unit IS NOT NULL)),
    CHECK ((kind = 'number') = (decimals IS NOT NULL))
);

-- One value per Tracker per day. `kind` repeats the Tracker's kind so the
-- foreign key refuses a value of another kind, and exactly the column of
-- that kind is set. A number is held in hundredths, so it stays exact.
CREATE TABLE tracker_entries (
    tracker_id uuid NOT NULL,
    kind text NOT NULL,
    on_date date NOT NULL,
    hundredths bigint CHECK (abs(hundredths) <= 99999999999),
    scale smallint CHECK (scale BETWEEN 1 AND 5),
    yes_no boolean,
    PRIMARY KEY (tracker_id, on_date),
    FOREIGN KEY (tracker_id, kind) REFERENCES trackers (id, kind) ON DELETE RESTRICT,
    CHECK ((kind = 'number') = (hundredths IS NOT NULL)),
    CHECK ((kind = 'scale') = (scale IS NOT NULL)),
    CHECK ((kind = 'yes_no') = (yes_no IS NOT NULL))
);

-- Lists and roll-ups read every value in a range of days.
CREATE INDEX tracker_entries_by_day ON tracker_entries (on_date);
