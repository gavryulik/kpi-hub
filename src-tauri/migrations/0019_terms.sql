-- Semesters and the archive of subjects.
-- A term is a semester the app has seen: `year` is the year the academic year starts in (2026 for
-- 2026/27), `half` is 1 (September - January) or 2 (February - summer). The KPI API has no semester
-- number or dates, so the app works them out itself (see `terms.rs`). The current term is the
-- setting 'current_term'; without it, today's date decides.
CREATE TABLE terms (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  year       INTEGER NOT NULL CHECK (year BETWEEN 2000 AND 2100),
  half       INTEGER NOT NULL CHECK (half IN (1, 2)),
  started_at TEXT NOT NULL,
  UNIQUE (year, half)
);

-- NULL: an active subject. Otherwise the term after which it went to «Архів».
ALTER TABLE subjects ADD COLUMN archived_term INTEGER REFERENCES terms(id) ON DELETE SET NULL;
