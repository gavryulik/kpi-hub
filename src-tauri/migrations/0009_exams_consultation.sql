-- Exams: the real API gives a `type`, so «консультація» becomes a kind of its own, and the demo
-- source is gone. SQLite cannot change a CHECK in place, so the table is rebuilt (rows are copied;
-- the stored exams are re-fetched from the API anyway). Leftover demo rows are not copied.

CREATE TABLE exams_new (
  id            INTEGER PRIMARY KEY AUTOINCREMENT,
  source        TEXT NOT NULL CHECK (source IN ('kpi')),
  ext_key       TEXT NOT NULL,
  discipline    TEXT NOT NULL,                       -- without the «(екзамен)» style suffix
  short_name    TEXT,
  kind          TEXT NOT NULL DEFAULT 'unknown' CHECK (kind IN ('exam','credit','consultation','unknown')),
  starts_at     TEXT,
  has_time      INTEGER NOT NULL DEFAULT 1,
  date_raw      TEXT NOT NULL DEFAULT '',
  room          TEXT,
  lecturer      TEXT,
  status        TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','cancelled')),
  changed_at    TEXT,
  prev_starts_at TEXT,
  prev_room     TEXT,
  first_seen_at TEXT NOT NULL,
  updated_at    TEXT NOT NULL,
  UNIQUE (source, ext_key)
);

INSERT INTO exams_new (id, source, ext_key, discipline, short_name, kind, starts_at, has_time, date_raw, room, lecturer,
                       status, changed_at, prev_starts_at, prev_room, first_seen_at, updated_at)
SELECT id, source, ext_key, discipline, short_name, kind, starts_at, has_time, date_raw, room, lecturer,
       status, changed_at, prev_starts_at, prev_room, first_seen_at, updated_at
FROM exams WHERE source = 'kpi';

DROP TABLE exams;
ALTER TABLE exams_new RENAME TO exams;
CREATE INDEX idx_exams_start ON exams(starts_at);
