-- Where a subject came from: 'schedule' (created by the automatic import from the KPI schedule) or
-- 'manual' (made by the user, also through «Створити предмет» in «Розклад»). A group change offers to
-- delete only 'schedule' subjects.
-- Existing data, the safe way: a subject counts as made by the import only when it is bound to a
-- schedule discipline and still carries exactly that discipline's name (the import names it so).
-- A renamed or hand-made subject stays 'manual' and is never offered for deletion.
ALTER TABLE subjects ADD COLUMN origin TEXT NOT NULL DEFAULT 'manual' CHECK (origin IN ('manual', 'schedule'));
UPDATE subjects
SET origin = 'schedule'
WHERE EXISTS (
  SELECT 1 FROM discipline_subjects ds WHERE ds.subject_id = subjects.id AND ds.discipline = subjects.name
);
