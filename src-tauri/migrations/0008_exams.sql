-- Session schedule (exams, credits) from the KPI schedule API.
-- The API has no "control type" field, so `kind` is only set when the discipline name makes it unambiguous.

CREATE TABLE exams (
  id            INTEGER PRIMARY KEY AUTOINCREMENT,
  source        TEXT NOT NULL CHECK (source IN ('kpi','demo')),
  ext_key       TEXT NOT NULL,                       -- API id, or a hash of discipline + raw date when there is none
  discipline    TEXT NOT NULL,                       -- as in the API; matched to subjects via discipline_subjects
  short_name    TEXT,
  kind          TEXT NOT NULL DEFAULT 'unknown' CHECK (kind IN ('exam','credit','unknown')),
  starts_at     TEXT,                                -- RFC 3339 UTC; NULL when the API date could not be read
  has_time      INTEGER NOT NULL DEFAULT 1,          -- 0 = the API gave only a date (stored as 00:00 Europe/Kyiv)
  date_raw      TEXT NOT NULL DEFAULT '',            -- the date exactly as received
  room          TEXT,
  lecturer      TEXT,
  status        TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','cancelled')),
  changed_at    TEXT,                                -- set when the date/time/room changed or the exam was cancelled
  prev_starts_at TEXT,                               -- what it was before the change
  prev_room     TEXT,
  first_seen_at TEXT NOT NULL,
  updated_at    TEXT NOT NULL,
  UNIQUE (source, ext_key)
);
CREATE INDEX idx_exams_start ON exams(starts_at);
