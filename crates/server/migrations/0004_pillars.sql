-- The one PillarsAndPurpose of the app. The key can only be true, so a
-- second row is impossible. The row is seeded as the empty set at version
-- 0, so every save is an UPDATE that checks the version it read.
-- Pillars keep their order.
CREATE TABLE pillars_and_purpose (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    purpose text NOT NULL,
    pillars text[] NOT NULL,
    version bigint NOT NULL CHECK (version >= 0)
);

INSERT INTO pillars_and_purpose (purpose, pillars, version) VALUES ('', '{}', 0);
