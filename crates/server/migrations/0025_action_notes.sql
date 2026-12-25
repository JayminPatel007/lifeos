-- What an Action says beside its title. An Action stored before this says
-- nothing more. The text is trimmed, and '' is no note, as for a Person.
ALTER TABLE actions ADD COLUMN note text NOT NULL DEFAULT '';
