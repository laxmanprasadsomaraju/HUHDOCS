-- Fields created from {{text tags}} cover the tag with white in the signed PDF.
ALTER TABLE signature_fields ADD COLUMN IF NOT EXISTS mask BOOLEAN NOT NULL DEFAULT false;
