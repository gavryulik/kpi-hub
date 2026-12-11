-- Core schema (stage 1). Never edit this file after release: add 0002_*.sql instead.

CREATE TABLE settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL            -- JSON
);

CREATE TABLE subjects (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  name       TEXT NOT NULL,
  short_name TEXT,
  teachers   TEXT NOT NULL DEFAULT '[]',   -- JSON array of strings
  color      TEXT NOT NULL DEFAULT '#6366f1',
  links      TEXT NOT NULL DEFAULT '[]',   -- JSON array of {label, url}
  grading    TEXT,                          -- JSON, filled in stage 5
  created_at TEXT NOT NULL
);

CREATE TABLE assignments (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  subject_id  INTEGER NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
  kind        TEXT NOT NULL DEFAULT 'lab'
              CHECK (kind IN ('lab','coursework','rgr','test','other')),
  number      INTEGER,
  title       TEXT NOT NULL DEFAULT '',
  description TEXT NOT NULL DEFAULT '',
  deadline_at TEXT,                         -- UTC ISO-8601
  status      TEXT NOT NULL DEFAULT 'todo'
              CHECK (status IN ('todo','in_progress','done','submitted','defended')),
  points      REAL,
  created_at  TEXT NOT NULL,
  updated_at  TEXT NOT NULL
);
CREATE INDEX idx_assignments_subject ON assignments(subject_id);
CREATE INDEX idx_assignments_deadline ON assignments(deadline_at);

CREATE TABLE deadlines (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  subject_id INTEGER REFERENCES subjects(id) ON DELETE SET NULL,
  title      TEXT NOT NULL,
  due_at     TEXT NOT NULL,                 -- UTC ISO-8601
  done       INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);
CREATE INDEX idx_deadlines_due ON deadlines(due_at);

CREATE TABLE notifications_sent (
  source     TEXT NOT NULL,                 -- 'assignment' | 'manual'
  source_id  INTEGER NOT NULL,
  offset_min INTEGER NOT NULL,
  due_at     TEXT NOT NULL,                 -- re-notify if the deadline is moved
  sent_at    TEXT NOT NULL,
  PRIMARY KEY (source, source_id, offset_min, due_at)
);
