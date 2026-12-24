-- The day of every month that a Routine comes on, or NULL for one that comes
-- on days of the week or on none, as every Routine stored before this. In a
-- month without that day it comes on the last one.
ALTER TABLE routines ADD COLUMN month_day smallint
    CHECK (month_day BETWEEN 1 AND 31),
    ADD CONSTRAINT routines_come_by_week_or_by_month
    CHECK (month_day IS NULL OR weekdays = '{}');
