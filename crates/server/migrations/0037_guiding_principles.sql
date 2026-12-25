-- The one page of Guiding Principles. As with pillars_and_purpose, the key can
-- only be true, and the row is there from the start as an empty text at
-- version 0, so every save is an UPDATE that checks the version it read.
CREATE TABLE guiding_principles (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    text text NOT NULL,
    version bigint NOT NULL CHECK (version >= 0)
);

INSERT INTO guiding_principles (text, version) VALUES ('', 0);
