-- Brand kits, branded email campaigns (design, audience by tags, documents, scheduling,
-- tracking, unsubscribe and suppression).

CREATE TABLE IF NOT EXISTS brand_kits (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  is_default BOOLEAN NOT NULL DEFAULT false,
  logo_url TEXT,                 -- https URL, or our own public logo route after an upload
  logo_file_key TEXT,
  logo_width INT NOT NULL DEFAULT 140 CHECK (logo_width BETWEEN 40 AND 400),
  primary_color TEXT NOT NULL DEFAULT '#1f3a2e',
  accent_color TEXT NOT NULL DEFAULT '#c8a24a',
  text_color TEXT NOT NULL DEFAULT '#1b1d1c',
  background_color TEXT NOT NULL DEFAULT '#f4f2ee',
  font_family TEXT NOT NULL DEFAULT 'Helvetica, Arial, sans-serif',
  heading_font TEXT NOT NULL DEFAULT 'Helvetica, Arial, sans-serif',
  button_radius INT NOT NULL DEFAULT 6 CHECK (button_radius BETWEEN 0 AND 40),
  email_theme TEXT NOT NULL DEFAULT 'classic',
  company_address TEXT NOT NULL DEFAULT '',
  footer_text TEXT NOT NULL DEFAULT '',
  social JSONB NOT NULL DEFAULT '{}',
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX IF NOT EXISTS brand_kits_one_default ON brand_kits (org_id) WHERE is_default;
CREATE INDEX IF NOT EXISTS brand_kits_org ON brand_kits (org_id);

-- Audience segmentation
ALTER TABLE contacts ADD COLUMN IF NOT EXISTS tags TEXT[] NOT NULL DEFAULT '{}';
CREATE INDEX IF NOT EXISTS contacts_tags ON contacts USING gin (tags);

CREATE TABLE IF NOT EXISTS email_templates (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  subject TEXT NOT NULL DEFAULT '',
  preheader TEXT NOT NULL DEFAULT '',
  theme TEXT NOT NULL DEFAULT 'classic',
  design JSONB NOT NULL DEFAULT '{"blocks":[]}',
  library_slug TEXT,
  created_by UUID REFERENCES users(id) ON DELETE SET NULL,
  archived_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS email_templates_org ON email_templates (org_id);

CREATE TABLE IF NOT EXISTS email_campaigns (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  subject TEXT NOT NULL DEFAULT '',
  preheader TEXT NOT NULL DEFAULT '',
  from_name TEXT NOT NULL DEFAULT '',
  reply_to TEXT,
  brand_kit_id UUID REFERENCES brand_kits(id) ON DELETE SET NULL,
  theme TEXT NOT NULL DEFAULT 'classic',
  design JSONB NOT NULL DEFAULT '{"blocks":[]}',
  audience JSONB NOT NULL DEFAULT '{"tags":[],"match":"any","contact_ids":[],"company_ids":[],"all_contacts":false,"consent":"marketing"}',
  tags TEXT[] NOT NULL DEFAULT '{}',
  attach_documents BOOLEAN NOT NULL DEFAULT false,
  track_opens BOOLEAN NOT NULL DEFAULT true,
  track_clicks BOOLEAN NOT NULL DEFAULT true,
  status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','scheduled','sending','sent','cancelled','failed')),
  scheduled_at TIMESTAMPTZ,
  schedule_tz TEXT,
  started_at TIMESTAMPTZ,
  sent_at TIMESTAMPTZ,
  last_error TEXT,
  created_by UUID REFERENCES users(id) ON DELETE SET NULL,
  archived_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS email_campaigns_org ON email_campaigns (org_id, status);
CREATE INDEX IF NOT EXISTS email_campaigns_due ON email_campaigns (scheduled_at) WHERE status = 'scheduled';

CREATE TABLE IF NOT EXISTS email_campaign_recipients (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  campaign_id UUID NOT NULL REFERENCES email_campaigns(id) ON DELETE CASCADE,
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  contact_id UUID REFERENCES contacts(id) ON DELETE SET NULL,
  email TEXT NOT NULL,
  name TEXT NOT NULL DEFAULT '',
  vars JSONB NOT NULL DEFAULT '{}',
  token_hash TEXT NOT NULL UNIQUE,
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','queued','sent','failed','skipped','cancelled')),
  skip_reason TEXT,
  outbox_id UUID,
  error TEXT,
  queued_at TIMESTAMPTZ, sent_at TIMESTAMPTZ,
  first_opened_at TIMESTAMPTZ, open_count INT NOT NULL DEFAULT 0,
  first_clicked_at TIMESTAMPTZ, click_count INT NOT NULL DEFAULT 0,
  unsubscribed_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (campaign_id, email)
);
CREATE INDEX IF NOT EXISTS ecr_campaign ON email_campaign_recipients (campaign_id, status);

CREATE TABLE IF NOT EXISTS email_campaign_events (
  id BIGSERIAL PRIMARY KEY,
  campaign_id UUID NOT NULL REFERENCES email_campaigns(id) ON DELETE CASCADE,
  recipient_id UUID NOT NULL REFERENCES email_campaign_recipients(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('open','click','unsubscribe','document')),
  url TEXT,
  user_agent TEXT,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS ece_campaign ON email_campaign_events (campaign_id, kind, created_at);

-- Addresses that must never receive marketing email from this organisation again.
CREATE TABLE IF NOT EXISTS email_suppressions (
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  email TEXT NOT NULL,
  reason TEXT NOT NULL CHECK (reason IN ('unsubscribed','bounced','complained','manual')),
  campaign_id UUID REFERENCES email_campaigns(id) ON DELETE SET NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (org_id, email)
);

-- Outbox carries campaign headers (List-Unsubscribe) and attachments.
ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS headers JSONB NOT NULL DEFAULT '[]';
ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS attachments JSONB NOT NULL DEFAULT '[]';
ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS from_name TEXT;
ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS reply_to TEXT;
ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS campaign_recipient_id UUID;

-- Every existing organisation gets a default brand kit built from its current branding.
INSERT INTO brand_kits (org_id, name, is_default, logo_url, primary_color)
SELECT o.id, o.name, true, o.brand_logo_url, coalesce(nullif(o.brand_color, ''), '#1f3a2e') FROM organizations o
WHERE NOT EXISTS (SELECT 1 FROM brand_kits b WHERE b.org_id = o.id);
