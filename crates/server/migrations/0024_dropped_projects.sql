-- A Project can be dropped, as a Goal can. Every stored status stays valid.
ALTER TABLE projects DROP CONSTRAINT projects_status_check;
ALTER TABLE projects ADD CONSTRAINT projects_status_check
    CHECK (status IN ('planned', 'active', 'on_hold', 'completed', 'dropped'));
