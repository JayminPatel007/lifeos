-- The day that an open Action began to wait for someone else. NULL when it does
-- not wait. An Action stored before this has none.
ALTER TABLE actions ADD COLUMN waiting_since date;
