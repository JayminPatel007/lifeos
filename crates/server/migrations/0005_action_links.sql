-- The Project an Action belongs to, or NULL when it belongs to nothing.
-- No feature deletes a Project. RESTRICT makes a future delete decide what
-- happens to the Project's Actions instead of unlinking them silently.
ALTER TABLE actions ADD COLUMN project_id uuid REFERENCES projects (id) ON DELETE RESTRICT;
