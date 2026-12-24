-- The one Person that an Action is about, beside its links and its NeuroBit.
-- An Action stored before this has none. The constraint has a name because the
-- server tells it apart from the other links of an Action.
ALTER TABLE actions ADD COLUMN person_id uuid
    CONSTRAINT actions_person REFERENCES people (id) ON DELETE RESTRICT;
