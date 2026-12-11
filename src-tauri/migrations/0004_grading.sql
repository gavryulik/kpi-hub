-- Stage 5: grading (РСО). The rules themselves live in `subjects.grading` (JSON, column exists since 0001);
-- earned points stay in `assignments.points`. This column links a work to a grading item.
ALTER TABLE assignments ADD COLUMN rso_item TEXT;   -- id of an item inside subjects.grading; NULL = match by kind/number
