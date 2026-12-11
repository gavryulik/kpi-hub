-- «Об'єднане оцінювання»: subjects whose grading is counted together (one 100-point rating).
-- The items, works and points stay with their subjects; the group only adds shared rules on top, so
-- removing it leaves every subject as it was. Nothing here limits a group to two members.
CREATE TABLE grading_groups (
  id                  INTEGER PRIMARY KEY AUTOINCREMENT,
  name                TEXT NOT NULL,
  control_type        TEXT NOT NULL CHECK (control_type IN ('exam','credit')),
  admission_threshold REAL,                      -- NULL = the group has no admission at all
  bonus_cap           REAL NOT NULL,             -- most bonus points of all parts together
  credit_work         INTEGER NOT NULL DEFAULT 0, -- below 60 a credit test can be written (shown as a note)
  scale               TEXT NOT NULL,             -- JSON, as in subjects.grading
  created_at          TEXT NOT NULL
);

CREATE TABLE grading_group_members (
  group_id   INTEGER NOT NULL REFERENCES grading_groups(id) ON DELETE CASCADE,
  subject_id INTEGER NOT NULL UNIQUE REFERENCES subjects(id) ON DELETE CASCADE,
  position   INTEGER NOT NULL,                   -- 0 = part 1
  max_points REAL NOT NULL,                      -- the part's share of the 100
  PRIMARY KEY (group_id, subject_id)
);
