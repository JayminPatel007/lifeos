-- The time of day an Action is for, on the client's clock. Most have none.
ALTER TABLE actions ADD COLUMN do_time time
    CHECK (do_time = date_trunc('minute', do_time::interval)::time);
