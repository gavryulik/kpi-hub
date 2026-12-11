-- Stage «Матеріали»: files and links attached to a subject.
-- Files are copies kept in <app data>/materials/<subject_id>/<stored_name>; only metadata lives here
-- (no BLOBs, no absolute paths: stored_name is a plain file name inside the subject's folder).
CREATE TABLE materials (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  subject_id  INTEGER NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
  kind        TEXT NOT NULL CHECK (kind IN ('file','link')),
  title       TEXT NOT NULL,                       -- name shown in the app (the file on disk keeps its own name)
  category    TEXT NOT NULL DEFAULT 'other'
              CHECK (category IN ('lecture','practice','lab','other')),
  stored_name TEXT,                                -- kind = 'file'
  url         TEXT,                                -- kind = 'link' (http/https only)
  size        INTEGER,                             -- bytes, files only
  added_at    TEXT NOT NULL,                       -- UTC ISO-8601
  CHECK (
    (kind = 'file' AND stored_name IS NOT NULL AND url IS NULL) OR
    (kind = 'link' AND url IS NOT NULL AND stored_name IS NULL)
  )
);
CREATE INDEX idx_materials_subject ON materials(subject_id);
-- Two files of one subject can never share a name (checked case-insensitively, like Windows and macOS do).
CREATE UNIQUE INDEX idx_materials_stored_name ON materials(subject_id, stored_name COLLATE NOCASE)
  WHERE stored_name IS NOT NULL;
