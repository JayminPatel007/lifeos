-- The day a Routine was created, as the client's calendar had it, so that a
-- new one is not said to be neglected. Routines stored before this take the
-- day of the server's clock.
ALTER TABLE routines ADD COLUMN created_on date;
UPDATE routines SET created_on = created_at::date;
ALTER TABLE routines ALTER COLUMN created_on SET NOT NULL;
