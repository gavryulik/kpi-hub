-- A work made from a РСО item used to get the item's name as its topic («МКР 1» next to «Контрольна №1»).
-- It has no topic now. One conservative rule: the topic is cleared only where it is exactly the name of the
-- РСО item the work is linked to. «Інше» works are left alone (their title is their name), and every other
-- topic stays as it is.
UPDATE assignments
SET title = ''
WHERE kind <> 'other'
  AND title <> ''
  AND rso_item IS NOT NULL
  AND EXISTS (
    SELECT 1
    FROM subjects s, json_each(s.grading, '$.items') it
    WHERE s.id = assignments.subject_id
      AND json_valid(s.grading)
      AND json_extract(it.value, '$.id') = assignments.rso_item
      AND json_extract(it.value, '$.name') = assignments.title
  );
