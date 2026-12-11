-- A work that was taken out of its grading item on purpose (the item was removed and the user chose
-- to keep the work) must not be matched to another item of the same kind automatically.
-- rso_item NULL + rso_detached = 0 → never linked, matched by kind and number (as before);
-- rso_detached = 1 → counts for nothing until the user links it to an item.
ALTER TABLE assignments ADD COLUMN rso_detached INTEGER NOT NULL DEFAULT 0;
