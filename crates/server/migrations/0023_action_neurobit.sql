-- The one NeuroBit that an Action puts to use, beside its Project or Routine
-- and its Topics. An Action stored before this has none. The constraint has a
-- name because the server tells it apart from the other links of an Action.
ALTER TABLE actions ADD COLUMN neurobit_id uuid
    CONSTRAINT actions_neurobit REFERENCES neurobits (id) ON DELETE RESTRICT;
