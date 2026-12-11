-- The user's decisions about disciplines of the schedule that overlap in time (electives, parallel
-- sections): hidden = 1 removes their classes from the screens and reminders. No data is deleted.
CREATE TABLE discipline_choices (
    discipline TEXT PRIMARY KEY NOT NULL,
    hidden     INTEGER NOT NULL CHECK (hidden IN (0, 1))
);
-- What is already in the schedule counts as decided (shown), so an update asks and changes nothing.
INSERT INTO discipline_choices (discipline, hidden)
SELECT DISTINCT name, 0 FROM lessons WHERE source = 'kpi';
