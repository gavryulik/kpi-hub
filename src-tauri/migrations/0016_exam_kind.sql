-- New work kind 'exam' (an exam element of the РСО gets a work of its own kind). SQLite can not alter a
-- CHECK constraint, so the table is rebuilt. Nothing references `assignments` with a foreign key, so
-- dropping the old table touches no other rows. Existing works, links to РСО items and points stay as
-- they are: a work of another kind linked to a bonus element keeps counting for it.
CREATE TABLE assignments_new (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  subject_id   INTEGER NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
  kind         TEXT NOT NULL DEFAULT 'lab'
               CHECK (kind IN ('lab','practical','coursework','rgr','test','exam','bonus','other')),
  number       INTEGER,
  title        TEXT NOT NULL DEFAULT '',
  description  TEXT NOT NULL DEFAULT '',
  deadline_at  TEXT,                         -- UTC ISO-8601
  status       TEXT NOT NULL DEFAULT 'todo'
               CHECK (status IN ('todo','in_progress','done','submitted')),
  points       REAL,
  created_at   TEXT NOT NULL,
  updated_at   TEXT NOT NULL,
  rso_item     TEXT,
  rso_detached INTEGER NOT NULL DEFAULT 0
);

INSERT INTO assignments_new
  (id, subject_id, kind, number, title, description, deadline_at, status, points, created_at, updated_at, rso_item, rso_detached)
SELECT id, subject_id, kind, number, title, description, deadline_at, status, points, created_at, updated_at, rso_item, rso_detached
FROM assignments;

-- Keep the id counter, so ids of deleted works are not handed out again.
DELETE FROM sqlite_sequence WHERE name = 'assignments_new';
INSERT INTO sqlite_sequence (name, seq) SELECT 'assignments_new', seq FROM sqlite_sequence WHERE name = 'assignments';

DROP TABLE assignments;
ALTER TABLE assignments_new RENAME TO assignments;
CREATE INDEX idx_assignments_subject ON assignments(subject_id);
CREATE INDEX idx_assignments_deadline ON assignments(deadline_at);
