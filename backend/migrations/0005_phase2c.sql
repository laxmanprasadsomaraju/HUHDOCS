-- Phase 2 (recovery, part 2): email delivery, reporting sharing/dashboards, workflow versions/cancel, idempotency, migration centre.

-- Email delivery layer: the outbox becomes a delivery queue with status, retries and provider ids.
ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS status TEXT NOT NULL DEFAULT 'queued';
ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS kind TEXT NOT NULL DEFAULT 'generic';
ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS html TEXT;
ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS attempts INT NOT NULL DEFAULT 0;
ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS last_error TEXT;
ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS provider TEXT;
ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS provider_message_id TEXT;
ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS message_id TEXT;
-- Existing rows predate delivery: mark them as captured so they are never sent retroactively.
UPDATE outbox_emails SET status='captured' WHERE status='queued' AND created_at < now();
CREATE INDEX IF NOT EXISTS outbox_status_idx ON outbox_emails(status, created_at);

-- Reporting: role-based sharing of saved reports and custom dashboards.
ALTER TABLE saved_reports ADD COLUMN IF NOT EXISTS visibility TEXT NOT NULL DEFAULT 'org' CHECK (visibility IN ('private','org','roles'));
ALTER TABLE saved_reports ADD COLUMN IF NOT EXISTS shared_roles TEXT[] NOT NULL DEFAULT '{}';
CREATE TABLE IF NOT EXISTS dashboards (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  widgets JSONB NOT NULL DEFAULT '[]',
  visibility TEXT NOT NULL DEFAULT 'org' CHECK (visibility IN ('private','org','roles')),
  shared_roles TEXT[] NOT NULL DEFAULT '{}',
  created_by UUID REFERENCES users(id),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS dashboards_org_idx ON dashboards(org_id);

-- Workflows: version history and run cancellation.
CREATE TABLE IF NOT EXISTS workflow_versions (
  workflow_id UUID NOT NULL REFERENCES workflows(id) ON DELETE CASCADE,
  version INT NOT NULL,
  definition JSONB NOT NULL,
  created_by UUID REFERENCES users(id),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (workflow_id, version)
);
INSERT INTO workflow_versions (workflow_id, version, definition) SELECT id, version, definition FROM workflows ON CONFLICT DO NOTHING;
ALTER TABLE workflow_runs DROP CONSTRAINT IF EXISTS workflow_runs_status_check;
ALTER TABLE workflow_runs ADD CONSTRAINT workflow_runs_status_check CHECK (status IN ('running','succeeded','failed','waiting','cancelled'));

-- Idempotency-Key storage (see src/idempotency.rs).
CREATE TABLE IF NOT EXISTS idempotency_keys (
  scope TEXT PRIMARY KEY,
  request_hash TEXT NOT NULL,
  status INT, body BYTEA, content_type TEXT,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idempotency_keys_created_idx ON idempotency_keys(created_at);

-- Migration centre (PandaDoc): runs, per-item results, resumable processing.
ALTER TABLE documents ADD COLUMN IF NOT EXISTS external_ref JSONB NOT NULL DEFAULT '{}';
CREATE INDEX IF NOT EXISTS documents_pandadoc_ref_idx ON documents(org_id, (external_ref->>'pandadoc_id')) WHERE external_ref ? 'pandadoc_id';
CREATE TABLE IF NOT EXISTS migration_runs (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  source TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'running',
  dry_run BOOLEAN NOT NULL,
  mapping JSONB NOT NULL DEFAULT '{}',
  summary JSONB NOT NULL DEFAULT '{}',
  created_by UUID REFERENCES users(id),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  finished_at TIMESTAMPTZ
);
CREATE TABLE IF NOT EXISTS migration_items (
  id BIGSERIAL PRIMARY KEY,
  run_id UUID NOT NULL REFERENCES migration_runs(id) ON DELETE CASCADE,
  entity TEXT NOT NULL,
  source JSONB NOT NULL,
  mapped JSONB,
  status TEXT NOT NULL DEFAULT 'pending',
  target_id UUID,
  message TEXT,
  processed_at TIMESTAMPTZ
);
CREATE INDEX IF NOT EXISTS migration_items_run_idx ON migration_items(run_id, status);
