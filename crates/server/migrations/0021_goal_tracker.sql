-- The Tracker that measures a Goal, or NULL when it names none, as every Goal
-- stored before this does. No feature deletes a Tracker: an archived one keeps
-- its Goals.
ALTER TABLE goals ADD COLUMN tracker_id uuid REFERENCES trackers (id) ON DELETE RESTRICT;
