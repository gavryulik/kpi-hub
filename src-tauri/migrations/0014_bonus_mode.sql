-- A bonus element of the РСО gets a mode: «inside» (part of the 100 points, the default) or «over»
-- (extra points on top). The rules are JSON in `subjects.grading`; the reader treats a missing
-- `bonusMode` as «inside», and this writes it out explicitly for the bonuses that exist now.
UPDATE subjects
SET grading = json_set(
  grading,
  '$.items',
  json((
    SELECT json_group_array(json(v))
    FROM (
      SELECT CASE
               WHEN json_extract(value, '$.kind') = 'bonus' AND json_extract(value, '$.bonusMode') IS NULL
               THEN json_set(value, '$.bonusMode', 'inside')
               ELSE value
             END AS v
      FROM json_each(subjects.grading, '$.items')
      ORDER BY key
    )
  ))
)
WHERE grading IS NOT NULL
  AND json_valid(grading)
  AND EXISTS (SELECT 1 FROM json_each(subjects.grading, '$.items') WHERE json_extract(value, '$.kind') = 'bonus');
