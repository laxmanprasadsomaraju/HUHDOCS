-- Phase 3: DocuSign-style field placement on uploaded PDFs.
-- Coordinates are fractions (0..1) of the page as displayed (after applying /Rotate),
-- origin top-left, so they are independent of zoom, page size and rotation.
ALTER TABLE signature_fields DROP CONSTRAINT IF EXISTS signature_fields_kind_check;
ALTER TABLE signature_fields ADD CONSTRAINT signature_fields_kind_check
  CHECK (kind IN ('signature','initials','date','text','checkbox','radio','dropdown','attachment','name','email'));
ALTER TABLE signature_fields
  ADD COLUMN IF NOT EXISTS page INT,                       -- 1-based; NULL = not positioned (block-editor documents)
  ADD COLUMN IF NOT EXISTS x NUMERIC(9,6), ADD COLUMN IF NOT EXISTS y NUMERIC(9,6), ADD COLUMN IF NOT EXISTS w NUMERIC(9,6), ADD COLUMN IF NOT EXISTS h NUMERIC(9,6),
  ADD COLUMN IF NOT EXISTS group_name TEXT,                -- radio buttons sharing a group
  ADD COLUMN IF NOT EXISTS option_value TEXT,              -- value of this radio button
  ADD COLUMN IF NOT EXISTS default_value TEXT,
  ADD COLUMN IF NOT EXISTS max_length INT,
  ADD COLUMN IF NOT EXISTS font_size NUMERIC(5,2) NOT NULL DEFAULT 11,
  ADD COLUMN IF NOT EXISTS sort INT NOT NULL DEFAULT 0;
ALTER TABLE signature_fields DROP CONSTRAINT IF EXISTS signature_fields_geom;
ALTER TABLE signature_fields ADD CONSTRAINT signature_fields_geom CHECK (page IS NULL OR (page >= 1 AND x >= 0 AND y >= 0 AND w > 0 AND h > 0 AND x + w <= 1.000001 AND y + h <= 1.000001));
CREATE INDEX IF NOT EXISTS signature_fields_doc ON signature_fields(document_id, page);

ALTER TABLE documents
  ADD COLUMN IF NOT EXISTS source_file_key TEXT,           -- the uploaded original; file_key becomes the signed output
  ADD COLUMN IF NOT EXISTS source_sha256 TEXT,
  ADD COLUMN IF NOT EXISTS pdf_pages JSONB,                -- [{"w":595.28,"h":841.89,"rotate":0}, ...] in PDF points (unrotated)
  ADD COLUMN IF NOT EXISTS fields_hash TEXT;               -- SHA-256 of the field layout frozen at send
UPDATE documents SET source_file_key = file_key WHERE kind = 'pdf' AND source_file_key IS NULL AND status IN ('draft','approved','awaiting_approval');

ALTER TABLE recipients ADD COLUMN IF NOT EXISTS phone TEXT;
