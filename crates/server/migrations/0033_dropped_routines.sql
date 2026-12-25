-- A Routine can be dropped, as a Project can. Every stored status stays valid.
ALTER TABLE routines DROP CONSTRAINT routines_status_check;
ALTER TABLE routines ADD CONSTRAINT routines_status_check
    CHECK (status IN ('active', 'paused', 'dropped'));
