-- Phase 4: Quick Sign — reusable PDF signing templates with named parties (roles).
-- A template holds the source PDF, its parties and role-based field layout; every send
-- creates an ordinary PDF document (a "submission") so signing, audit and flattening are shared.
CREATE TABLE IF NOT EXISTS sign_templates (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
  folder TEXT NOT NULL DEFAULT 'Default',
  source_file_key TEXT NOT NULL,
  source_sha256 TEXT NOT NULL,
  pdf_pages JSONB NOT NULL DEFAULT '[]',
  roles JSONB NOT NULL DEFAULT '["First party"]',
  fields JSONB NOT NULL DEFAULT '[]',
  message TEXT,
  library_slug TEXT,
  created_by UUID REFERENCES users(id) ON DELETE SET NULL,
  archived_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS sign_templates_org ON sign_templates (org_id, archived_at, updated_at DESC);

ALTER TABLE documents ADD COLUMN IF NOT EXISTS sign_template_id UUID REFERENCES sign_templates(id) ON DELETE SET NULL;
CREATE INDEX IF NOT EXISTS documents_sign_template ON documents (sign_template_id) WHERE sign_template_id IS NOT NULL;

-- More field types (DocuSeal parity): number, phone, multiple choice, image, stamp, file attachment.
ALTER TABLE signature_fields DROP CONSTRAINT IF EXISTS signature_fields_kind_check;
ALTER TABLE signature_fields ADD CONSTRAINT signature_fields_kind_check
  CHECK (kind IN ('signature','initials','date','text','checkbox','radio','dropdown','attachment','name','email',
                  'number','phone','multiple','image','stamp','file'));

-- Download links for completed documents: one row per link, so the signer's on-screen
-- download and the emailed copy no longer overwrite each other.
CREATE TABLE IF NOT EXISTS download_links (
  token_hash TEXT PRIMARY KEY,
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
  recipient_id UUID REFERENCES recipients(id) ON DELETE CASCADE,
  expires_at TIMESTAMPTZ NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS download_links_doc ON download_links (document_id);

-- How signing links reach recipients: email (default), sms (needs SMS_PROVIDER), or none
-- (links are only shown to the sender, DocuSeal's "Send email" unticked).
ALTER TABLE documents ADD COLUMN IF NOT EXISTS delivery TEXT NOT NULL DEFAULT 'email' CHECK (delivery IN ('email','sms','none'));
