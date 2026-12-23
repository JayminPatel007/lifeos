-- The day a Goal was created, as the client's calendar had it, so that no
-- screen counts the weeks before it as missed. Goals stored before this
-- take the day of the server's clock.
ALTER TABLE goals ADD COLUMN created_on date;
UPDATE goals SET created_on = created_at::date;
ALTER TABLE goals ALTER COLUMN created_on SET NOT NULL;
