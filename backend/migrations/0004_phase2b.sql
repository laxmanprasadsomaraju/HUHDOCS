-- Phase 2 (recovery): recipient quote selection, inline comment anchors, PDF field placement.

-- A recipient's adjustment of permitted options on the quote bound to a sent document.
CREATE TABLE IF NOT EXISTS quote_selections (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
  recipient_id UUID NOT NULL REFERENCES recipients(id) ON DELETE CASCADE,
  quote_id UUID NOT NULL REFERENCES quotes(id),
  selections JSONB NOT NULL,      -- what the recipient asked for: [{sku, selected, quantity}]
  input JSONB NOT NULL,           -- full engine input after applying the selections
  totals JSONB NOT NULL,          -- engine output (authoritative, backend-calculated)
  totals_hash TEXT NOT NULL,      -- SHA-256 of the canonical totals JSON, bound into the certificate
  status TEXT NOT NULL CHECK (status IN ('accepted','needs_approval','approved','rejected','superseded')),
  reasons TEXT[] NOT NULL DEFAULT '{}',
  decided_by UUID REFERENCES users(id),
  decided_at TIMESTAMPTZ,
  accepted_quote_id UUID REFERENCES quotes(id),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS quote_selections_doc_idx ON quote_selections(document_id, created_at DESC);

-- Inline comments: the quoted text a comment is anchored to.
ALTER TABLE document_comments ADD COLUMN IF NOT EXISTS anchor_text TEXT;

-- Signature fields placed on uploaded PDFs (page 1-based; x/y/w/h as fractions of the page box).
ALTER TABLE signature_fields ADD COLUMN IF NOT EXISTS page INT;
ALTER TABLE signature_fields ADD COLUMN IF NOT EXISTS x NUMERIC(6,5);
ALTER TABLE signature_fields ADD COLUMN IF NOT EXISTS y NUMERIC(6,5);
ALTER TABLE signature_fields ADD COLUMN IF NOT EXISTS w NUMERIC(6,5);
ALTER TABLE signature_fields ADD COLUMN IF NOT EXISTS h NUMERIC(6,5);

