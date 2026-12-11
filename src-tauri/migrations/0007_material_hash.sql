-- Duplicate protection: SHA-256 of a file's content (hex), computed while the file is copied in.
-- Materials added before this migration have no hash; it is computed lazily the first time a new file
-- of the same size is checked against them, and saved then.
ALTER TABLE materials ADD COLUMN content_hash TEXT;
CREATE INDEX idx_materials_hash ON materials(subject_id, size, content_hash);
