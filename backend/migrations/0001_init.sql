-- Wigmore Doc — initial schema
-- Every tenant-owned table carries org_id. All application queries filter on org_id
-- (object-level authorisation, enforced in the repository layer and covered by the
-- cross-tenant integration tests). Postgres RLS is a documented roadmap item.

CREATE EXTENSION IF NOT EXISTS pgcrypto;

-- ───────────── Tenancy & identity ─────────────
CREATE TABLE plans (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  monthly_price_eur NUMERIC(12,2) NOT NULL,
  max_users INT NOT NULL,
  max_documents_per_month INT NOT NULL,
  max_storage_mb INT NOT NULL,
  ai_credits_per_month INT NOT NULL,
  features JSONB NOT NULL DEFAULT '{}'
);

CREATE TABLE organizations (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  name TEXT NOT NULL,
  slug TEXT NOT NULL UNIQUE,
  plan_id TEXT NOT NULL REFERENCES plans(id) DEFAULT 'free',
  data_region TEXT NOT NULL DEFAULT 'eu-west',
  brand_color TEXT NOT NULL DEFAULT '#1F3A2E',
  brand_logo_url TEXT,
  custom_domain TEXT,
  retention_days INT NOT NULL DEFAULT 2555, -- ~7 years default for signed records
  feature_flags JSONB NOT NULL DEFAULT '{}',
  suspended BOOLEAN NOT NULL DEFAULT false,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE workspaces (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE users (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  email TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  password_hash TEXT NOT NULL,
  totp_secret TEXT,
  mfa_enabled BOOLEAN NOT NULL DEFAULT false,
  is_platform_admin BOOLEAN NOT NULL DEFAULT false,
  failed_logins INT NOT NULL DEFAULT 0,
  locked_until TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- role: owner | admin | manager | member | viewer ; permissions: extra custom grants
CREATE TABLE memberships (
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('owner','admin','manager','member','viewer')),
  permissions TEXT[] NOT NULL DEFAULT '{}',
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (org_id, user_id)
);

CREATE TABLE invitations (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  email TEXT NOT NULL,
  role TEXT NOT NULL,
  token_hash TEXT NOT NULL UNIQUE,
  invited_by UUID REFERENCES users(id),
  expires_at TIMESTAMPTZ NOT NULL,
  accepted_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- opaque session tokens; only SHA-256 of the token is stored
CREATE TABLE sessions (
  token_hash TEXT PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  mfa_passed BOOLEAN NOT NULL DEFAULT false,
  ip TEXT, user_agent TEXT,
  expires_at TIMESTAMPTZ NOT NULL,
  revoked_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE api_keys (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  prefix TEXT NOT NULL,
  key_hash TEXT NOT NULL UNIQUE,
  scopes TEXT[] NOT NULL DEFAULT '{read,write}',
  last_used_at TIMESTAMPTZ,
  revoked_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ───────────── CRM ─────────────
CREATE TABLE companies (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  name TEXT NOT NULL, domain TEXT, industry TEXT, country TEXT, vat_number TEXT,
  owner_id UUID REFERENCES users(id),
  external_ref JSONB NOT NULL DEFAULT '{}',
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ON companies(org_id, name);

CREATE TABLE contacts (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  company_id UUID REFERENCES companies(id) ON DELETE SET NULL,
  first_name TEXT NOT NULL, last_name TEXT NOT NULL DEFAULT '',
  email TEXT NOT NULL, phone TEXT, title TEXT,
  marketing_consent BOOLEAN NOT NULL DEFAULT false,
  erased_at TIMESTAMPTZ,
  external_ref JSONB NOT NULL DEFAULT '{}',
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ON contacts(org_id, email);

-- ───────────── Catalogue / CPQ ─────────────
CREATE TABLE price_books (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  name TEXT NOT NULL, currency TEXT NOT NULL DEFAULT 'EUR',
  is_default BOOLEAN NOT NULL DEFAULT false,
  company_id UUID REFERENCES companies(id) ON DELETE CASCADE, -- customer-specific book
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE products (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  sku TEXT NOT NULL, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '',
  category TEXT NOT NULL DEFAULT 'General',
  charge_type TEXT NOT NULL CHECK (charge_type IN ('one_time','recurring','usage')),
  billing_period_months INT NOT NULL DEFAULT 1,
  pricing_model TEXT NOT NULL DEFAULT 'flat' CHECK (pricing_model IN ('flat','tiered','volume')),
  unit_cost NUMERIC(18,4) NOT NULL DEFAULT 0,
  tax_rate NUMERIC(7,4) NOT NULL DEFAULT 0,
  min_qty NUMERIC(18,4) NOT NULL DEFAULT 1,
  max_qty NUMERIC(18,4),
  requires_skus TEXT[] NOT NULL DEFAULT '{}',
  bundle_skus TEXT[] NOT NULL DEFAULT '{}',
  active BOOLEAN NOT NULL DEFAULT true,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (org_id, sku)
);

CREATE TABLE price_book_entries (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  price_book_id UUID NOT NULL REFERENCES price_books(id) ON DELETE CASCADE,
  product_id UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
  unit_price NUMERIC(18,4) NOT NULL,
  tiers JSONB NOT NULL DEFAULT '[]', -- [{"up_to": "10", "unit_price": "9.00"}, {"up_to": null, ...}]
  UNIQUE (price_book_id, product_id)
);

CREATE TABLE quotes (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  number TEXT NOT NULL,
  version INT NOT NULL DEFAULT 1,
  parent_quote_id UUID REFERENCES quotes(id),
  company_id UUID REFERENCES companies(id),
  contact_id UUID REFERENCES contacts(id),
  owner_id UUID REFERENCES users(id),
  price_book_id UUID REFERENCES price_books(id),
  currency TEXT NOT NULL DEFAULT 'EUR',
  status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','pending_approval','approved','rejected','sent','accepted','declined','superseded')),
  input JSONB NOT NULL,          -- full engine input (lines, discounts, terms)
  totals JSONB NOT NULL,         -- engine output (authoritative)
  approval_reasons TEXT[] NOT NULL DEFAULT '{}',
  approved_by UUID REFERENCES users(id),
  approved_at TIMESTAMPTZ,
  document_id UUID,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ON quotes(org_id, status);

-- ───────────── Documents ─────────────
CREATE TABLE folders (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  parent_id UUID REFERENCES folders(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE templates (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID REFERENCES organizations(id) ON DELETE CASCADE, -- NULL = global starter template
  name TEXT NOT NULL, category TEXT NOT NULL, description TEXT NOT NULL DEFAULT '',
  is_legal BOOLEAN NOT NULL DEFAULT false,
  content JSONB NOT NULL,          -- Tiptap/ProseMirror JSON
  variables TEXT[] NOT NULL DEFAULT '{}',
  locked_sections TEXT[] NOT NULL DEFAULT '{}',
  requires_approval BOOLEAN NOT NULL DEFAULT false,
  page_size TEXT NOT NULL DEFAULT 'A4',
  version INT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE content_blocks (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  name TEXT NOT NULL, kind TEXT NOT NULL DEFAULT 'section', -- section | clause
  content JSONB NOT NULL,
  approved BOOLEAN NOT NULL DEFAULT false,
  risk_level TEXT NOT NULL DEFAULT 'standard',
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE documents (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  workspace_id UUID REFERENCES workspaces(id),
  folder_id UUID REFERENCES folders(id) ON DELETE SET NULL,
  template_id UUID REFERENCES templates(id) ON DELETE SET NULL,
  owner_id UUID REFERENCES users(id),
  title TEXT NOT NULL,
  kind TEXT NOT NULL DEFAULT 'document', -- document | proposal | quote | contract | pdf
  status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','awaiting_approval','approved','sent','viewed','partially_signed','completed','declined','expired','voided')),
  content JSONB NOT NULL DEFAULT '{"type":"doc","content":[]}',
  variables JSONB NOT NULL DEFAULT '{}',
  page_settings JSONB NOT NULL DEFAULT '{"size":"A4","margin_mm":20}',
  tags TEXT[] NOT NULL DEFAULT '{}',
  signing_mode TEXT NOT NULL DEFAULT 'sequential' CHECK (signing_mode IN ('sequential','parallel')),
  signature_level TEXT NOT NULL DEFAULT 'SES' CHECK (signature_level IN ('SES','AES','QES')),
  frozen_revision INT,
  frozen_hash TEXT,
  file_key TEXT,
  expires_at TIMESTAMPTZ,
  archived_at TIMESTAMPTZ,
  deleted_at TIMESTAMPTZ,
  completed_at TIMESTAMPTZ,
  sent_at TIMESTAMPTZ,
  revision INT NOT NULL DEFAULT 1,
  search tsvector,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ON documents(org_id, status);
CREATE INDEX ON documents(org_id, updated_at DESC);
CREATE INDEX documents_search_idx ON documents USING gin(search);

CREATE TABLE document_versions (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
  revision INT NOT NULL,
  content JSONB NOT NULL,
  variables JSONB NOT NULL,
  content_hash TEXT NOT NULL,
  author_id UUID REFERENCES users(id),
  immutable BOOLEAN NOT NULL DEFAULT false,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (document_id, revision)
);

CREATE TABLE document_comments (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
  parent_id UUID REFERENCES document_comments(id) ON DELETE CASCADE,
  author_id UUID REFERENCES users(id),
  author_label TEXT NOT NULL,
  body TEXT NOT NULL,
  mentions TEXT[] NOT NULL DEFAULT '{}',
  anchor TEXT,
  resolved BOOLEAN NOT NULL DEFAULT false,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE approvals (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  subject_type TEXT NOT NULL, subject_id UUID NOT NULL,
  requested_by UUID REFERENCES users(id),
  approver_role TEXT NOT NULL DEFAULT 'manager',
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','approved','rejected')),
  reason TEXT, decided_by UUID REFERENCES users(id), decided_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ───────────── Signing ─────────────
CREATE TABLE recipients (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
  contact_id UUID REFERENCES contacts(id),
  name TEXT NOT NULL, email TEXT NOT NULL,
  role TEXT NOT NULL DEFAULT 'signer' CHECK (role IN ('signer','approver','viewer','cc')),
  signing_order INT NOT NULL DEFAULT 1,
  auth_method TEXT NOT NULL DEFAULT 'email_link' CHECK (auth_method IN ('email_link','email_otp','access_code')),
  access_code_hash TEXT,
  otp_hash TEXT, otp_expires_at TIMESTAMPTZ,
  token_hash TEXT UNIQUE,
  token_expires_at TIMESTAMPTZ,
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','sent','viewed','signed','declined')),
  consent_at TIMESTAMPTZ,
  viewed_at TIMESTAMPTZ, signed_at TIMESTAMPTZ, declined_at TIMESTAMPTZ,
  decline_reason TEXT,
  last_reminder_at TIMESTAMPTZ, reminder_count INT NOT NULL DEFAULT 0,
  deadline TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE signature_fields (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
  recipient_id UUID NOT NULL REFERENCES recipients(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('signature','initials','date','text','checkbox','dropdown','attachment')),
  label TEXT NOT NULL DEFAULT '',
  required BOOLEAN NOT NULL DEFAULT true,
  options TEXT[] NOT NULL DEFAULT '{}',
  value TEXT,
  signature_method TEXT CHECK (signature_method IN ('typed','drawn','uploaded')),
  filled_at TIMESTAMPTZ
);

-- Append-only, hash-chained evidence log (per document). UPDATE/DELETE blocked by trigger.
CREATE TABLE audit_events (
  id BIGSERIAL PRIMARY KEY,
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  document_id UUID,
  actor TEXT NOT NULL,
  action TEXT NOT NULL,
  ip TEXT, user_agent TEXT,
  details JSONB NOT NULL DEFAULT '{}',
  prev_hash TEXT NOT NULL,
  hash TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ON audit_events(org_id, document_id, id);

CREATE OR REPLACE FUNCTION forbid_mutation() RETURNS trigger AS $$
BEGIN
  RAISE EXCEPTION 'audit_events is append-only';
END; $$ LANGUAGE plpgsql;
CREATE TRIGGER audit_events_immutable BEFORE UPDATE OR DELETE ON audit_events
  FOR EACH ROW EXECUTE FUNCTION forbid_mutation();

CREATE OR REPLACE FUNCTION forbid_immutable_version_change() RETURNS trigger AS $$
BEGIN
  IF OLD.immutable THEN RAISE EXCEPTION 'signed document versions are immutable'; END IF;
  RETURN NEW;
END; $$ LANGUAGE plpgsql;
CREATE TRIGGER document_versions_immutable BEFORE UPDATE ON document_versions
  FOR EACH ROW EXECUTE FUNCTION forbid_immutable_version_change();

-- Activity (analytics) events: observed events only
CREATE TABLE activity_events (
  id BIGSERIAL PRIMARY KEY,
  org_id UUID NOT NULL,
  document_id UUID,
  recipient_id UUID,
  kind TEXT NOT NULL, -- created|sent|viewed|page_view|signed|completed|declined|payment
  page INT,
  duration_ms INT,
  occurred_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ON activity_events(org_id, kind, occurred_at);
CREATE INDEX ON activity_events(org_id, document_id);

-- ───────────── Payments ─────────────
CREATE TABLE payments (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  document_id UUID REFERENCES documents(id),
  quote_id UUID REFERENCES quotes(id),
  provider TEXT NOT NULL, -- sandbox | stripe
  provider_ref TEXT NOT NULL,
  amount NUMERIC(18,2) NOT NULL, currency TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','succeeded','failed','refunded')),
  idempotency_key TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (org_id, idempotency_key),
  UNIQUE (provider, provider_ref)
);

CREATE TABLE webhook_receipts (
  provider TEXT NOT NULL, event_id TEXT NOT NULL,
  received_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (provider, event_id)
);

CREATE TABLE webhook_endpoints (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  url TEXT NOT NULL, secret TEXT NOT NULL, events TEXT[] NOT NULL DEFAULT '{*}',
  active BOOLEAN NOT NULL DEFAULT true,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ───────────── Contracts (CLM) ─────────────
CREATE TABLE contracts (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  document_id UUID REFERENCES documents(id) ON DELETE SET NULL,
  title TEXT NOT NULL,
  category TEXT NOT NULL DEFAULT 'Customer',
  counterparty_company_id UUID REFERENCES companies(id),
  owner_id UUID REFERENCES users(id),
  value NUMERIC(18,2) NOT NULL DEFAULT 0, currency TEXT NOT NULL DEFAULT 'EUR',
  effective_date DATE, expiration_date DATE,
  auto_renew BOOLEAN NOT NULL DEFAULT false,
  renewal_term_months INT NOT NULL DEFAULT 12,
  notice_period_days INT NOT NULL DEFAULT 30,
  status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('draft','active','expiring','expired','terminated','renewed')),
  risk_score INT,
  source_text TEXT,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE contract_extractions (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  contract_id UUID NOT NULL REFERENCES contracts(id) ON DELETE CASCADE,
  field TEXT NOT NULL, value TEXT NOT NULL,
  source_excerpt TEXT NOT NULL, source_offset INT NOT NULL,
  method TEXT NOT NULL, -- rules | ai:<provider>
  confirmed_by UUID REFERENCES users(id), confirmed_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE obligations (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  contract_id UUID NOT NULL REFERENCES contracts(id) ON DELETE CASCADE,
  description TEXT NOT NULL, owner_id UUID REFERENCES users(id),
  due_date DATE, status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','done','overdue')),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE contract_amendments (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  contract_id UUID NOT NULL REFERENCES contracts(id) ON DELETE CASCADE,
  summary TEXT NOT NULL, changes JSONB NOT NULL DEFAULT '{}',
  effective_date DATE,
  created_by UUID REFERENCES users(id),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE reminders (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  subject_type TEXT NOT NULL, subject_id UUID NOT NULL,
  remind_at TIMESTAMPTZ NOT NULL, message TEXT NOT NULL,
  sent_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ───────────── Forms & Workflows ─────────────
CREATE TABLE forms (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  schema JSONB NOT NULL, -- {fields:[{key,label,type,required,options,show_if:{field,equals}}]}
  public_slug TEXT NOT NULL UNIQUE,
  is_public BOOLEAN NOT NULL DEFAULT true,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE form_submissions (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  form_id UUID NOT NULL REFERENCES forms(id) ON DELETE CASCADE,
  data JSONB NOT NULL,
  ip TEXT,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE workflows (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  trigger TEXT NOT NULL,
  definition JSONB NOT NULL, -- {steps:[{id,type,config,next,on_true,on_false}]}
  version INT NOT NULL DEFAULT 1,
  active BOOLEAN NOT NULL DEFAULT true,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE workflow_runs (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  workflow_id UUID NOT NULL REFERENCES workflows(id) ON DELETE CASCADE,
  workflow_version INT NOT NULL,
  idempotency_key TEXT NOT NULL,
  test_mode BOOLEAN NOT NULL DEFAULT false,
  status TEXT NOT NULL DEFAULT 'running' CHECK (status IN ('running','succeeded','failed','waiting')),
  input JSONB NOT NULL,
  log JSONB NOT NULL DEFAULT '[]',
  error TEXT,
  attempts INT NOT NULL DEFAULT 0,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  finished_at TIMESTAMPTZ,
  UNIQUE (workflow_id, idempotency_key)
);

CREATE TABLE tasks (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  title TEXT NOT NULL, assignee_id UUID REFERENCES users(id),
  related_type TEXT, related_id UUID,
  done BOOLEAN NOT NULL DEFAULT false,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ───────────── Deal rooms ─────────────
CREATE TABLE deal_rooms (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  company_id UUID REFERENCES companies(id),
  welcome_message TEXT NOT NULL DEFAULT '',
  video_url TEXT,
  slug TEXT NOT NULL UNIQUE,
  password_hash TEXT,
  expires_at TIMESTAMPTZ,
  allow_download BOOLEAN NOT NULL DEFAULT false,
  watermark BOOLEAN NOT NULL DEFAULT true,
  status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','won','lost','closed')),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE deal_room_documents (
  deal_room_id UUID NOT NULL REFERENCES deal_rooms(id) ON DELETE CASCADE,
  document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
  org_id UUID NOT NULL,
  PRIMARY KEY (deal_room_id, document_id)
);
CREATE TABLE deal_room_stakeholders (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL,
  deal_room_id UUID NOT NULL REFERENCES deal_rooms(id) ON DELETE CASCADE,
  name TEXT NOT NULL, email TEXT NOT NULL, side TEXT NOT NULL DEFAULT 'buyer',
  access_token_hash TEXT UNIQUE,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE deal_room_milestones (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL,
  deal_room_id UUID NOT NULL REFERENCES deal_rooms(id) ON DELETE CASCADE,
  title TEXT NOT NULL, owner_side TEXT NOT NULL DEFAULT 'buyer',
  due_date DATE, done BOOLEAN NOT NULL DEFAULT false,
  position INT NOT NULL DEFAULT 0
);
CREATE TABLE deal_room_comments (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL,
  deal_room_id UUID NOT NULL REFERENCES deal_rooms(id) ON DELETE CASCADE,
  author TEXT NOT NULL, body TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE deal_room_views (
  id BIGSERIAL PRIMARY KEY,
  org_id UUID NOT NULL,
  deal_room_id UUID NOT NULL REFERENCES deal_rooms(id) ON DELETE CASCADE,
  viewer TEXT NOT NULL, document_id UUID,
  occurred_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ───────────── Integrations / AI / usage / admin ─────────────
CREATE TABLE connectors (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  provider TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'disconnected',
  config JSONB NOT NULL DEFAULT '{}',
  field_mapping JSONB NOT NULL DEFAULT '{}',
  encrypted_credentials TEXT,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (org_id, provider)
);
CREATE TABLE connector_sync_logs (
  id BIGSERIAL PRIMARY KEY,
  org_id UUID NOT NULL,
  connector_id UUID NOT NULL REFERENCES connectors(id) ON DELETE CASCADE,
  direction TEXT NOT NULL, status TEXT NOT NULL, attempts INT NOT NULL DEFAULT 1,
  message TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE ai_requests (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  user_id UUID REFERENCES users(id),
  capability TEXT NOT NULL, provider TEXT NOT NULL,
  input_tokens INT NOT NULL DEFAULT 0, output_tokens INT NOT NULL DEFAULT 0,
  cost_eur NUMERIC(12,6) NOT NULL DEFAULT 0,
  requires_human_approval BOOLEAN NOT NULL DEFAULT false,
  approved_by UUID REFERENCES users(id),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE usage_records (
  id BIGSERIAL PRIMARY KEY,
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  metric TEXT NOT NULL, -- documents_created | storage_bytes | ai_credits | pdf_renders | emails
  quantity BIGINT NOT NULL,
  unit_cost_eur NUMERIC(12,6) NOT NULL DEFAULT 0,
  occurred_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ON usage_records(org_id, metric, occurred_at);

CREATE TABLE notifications (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  user_id UUID REFERENCES users(id) ON DELETE CASCADE,
  title TEXT NOT NULL, body TEXT NOT NULL DEFAULT '', link TEXT,
  read_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Outbound email outbox (dev: viewable in UI / logs; prod: SMTP provider drains it)
CREATE TABLE outbox_emails (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID REFERENCES organizations(id) ON DELETE CASCADE,
  to_email TEXT NOT NULL, subject TEXT NOT NULL, body TEXT NOT NULL,
  sent_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Background jobs (Postgres-backed queue with SKIP LOCKED; Redis optional)
CREATE TABLE jobs (
  id BIGSERIAL PRIMARY KEY,
  org_id UUID,
  kind TEXT NOT NULL,
  payload JSONB NOT NULL,
  run_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  attempts INT NOT NULL DEFAULT 0,
  max_attempts INT NOT NULL DEFAULT 5,
  status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued','running','done','failed')),
  last_error TEXT,
  dedupe_key TEXT UNIQUE,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ON jobs(status, run_at);

CREATE TABLE files (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  key TEXT NOT NULL UNIQUE,
  filename TEXT NOT NULL, mime TEXT NOT NULL, size_bytes BIGINT NOT NULL,
  sha256 TEXT NOT NULL,
  scan_status TEXT NOT NULL DEFAULT 'clean',
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO plans VALUES
 ('free','Free',0,2,25,100,50,'{"deal_rooms":false,"workflows":false,"api":true}'),
 ('team','Team',29,25,1000,10240,2000,'{"deal_rooms":true,"workflows":true,"api":true}'),
 ('business','Business',79,250,20000,102400,20000,'{"deal_rooms":true,"workflows":true,"api":true,"sso":true}'),
 ('enterprise','Enterprise',0,100000,1000000,1048576,1000000,'{"deal_rooms":true,"workflows":true,"api":true,"sso":true,"qes":true}');
