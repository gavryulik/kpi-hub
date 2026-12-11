-- Stage 2: schedule cache, manual lessons, user overrides and subject bindings.

CREATE TABLE kpi_groups (
  id      INTEGER PRIMARY KEY,           -- id from the KPI schedule API
  name    TEXT NOT NULL,
  faculty TEXT NOT NULL DEFAULT '',
  norm    TEXT NOT NULL                  -- normalized name for search
);
CREATE INDEX idx_kpi_groups_norm ON kpi_groups(norm);

CREATE TABLE lessons (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  source     TEXT NOT NULL CHECK (source IN ('kpi','manual')),
  week       INTEGER NOT NULL CHECK (week IN (1,2)),
  day        INTEGER NOT NULL CHECK (day BETWEEN 1 AND 7),   -- 1 = Monday
  start      TEXT NOT NULL,                                   -- 'HH:MM', Europe/Kyiv
  name       TEXT NOT NULL,
  kind       TEXT NOT NULL CHECK (kind IN ('lec','prac','lab','other')),
  lecturer   TEXT,
  location   TEXT,                                            -- from API (currently always empty)
  dates      TEXT NOT NULL DEFAULT '[]',                      -- JSON array of 'YYYY-MM-DD'
  lesson_key TEXT NOT NULL
);
CREATE INDEX idx_lessons_slot ON lessons(week, day, start);

-- Room / link entered by the user; keyed by lesson_key so it survives schedule refreshes.
CREATE TABLE lesson_overrides (
  lesson_key TEXT PRIMARY KEY,
  room       TEXT,
  url        TEXT
);

-- Discipline name from the schedule → user's subject (shared color, deadlines, etc.).
CREATE TABLE discipline_subjects (
  discipline TEXT PRIMARY KEY,
  subject_id INTEGER NOT NULL REFERENCES subjects(id) ON DELETE CASCADE
);
