-- Phase 3: integration framework (OAuth connections, sync logs with HTTP detail, inbound webhook replay protection)
ALTER TABLE connectors ADD COLUMN IF NOT EXISTS auth_type TEXT NOT NULL DEFAULT 'api_key';
ALTER TABLE connectors ADD COLUMN IF NOT EXISTS scopes TEXT[] NOT NULL DEFAULT '{}';
ALTER TABLE connectors ADD COLUMN IF NOT EXISTS external_account TEXT;
ALTER TABLE connectors ADD COLUMN IF NOT EXISTS connected_by UUID;
ALTER TABLE connectors ADD COLUMN IF NOT EXISTS last_sync_at TIMESTAMPTZ;
ALTER TABLE connectors ADD COLUMN IF NOT EXISTS webhook_secret TEXT;
ALTER TABLE connector_sync_logs ADD COLUMN IF NOT EXISTS http_status INT;
ALTER TABLE connector_sync_logs ADD COLUMN IF NOT EXISTS duration_ms INT;
ALTER TABLE connector_sync_logs ADD COLUMN IF NOT EXISTS records INT;
ALTER TABLE connector_sync_logs ADD COLUMN IF NOT EXISTS operation TEXT;
CREATE TABLE IF NOT EXISTS oauth_states (
  state TEXT PRIMARY KEY,
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  user_id UUID,
  provider TEXT NOT NULL,
  code_verifier TEXT NOT NULL,
  redirect_uri TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE IF NOT EXISTS integration_events (
  id BIGSERIAL PRIMARY KEY,
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  provider TEXT NOT NULL,
  event_key TEXT NOT NULL,
  payload JSONB NOT NULL DEFAULT '{}',
  received_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (provider, event_key)
);
CREATE INDEX IF NOT EXISTS integration_events_org ON integration_events(org_id, received_at DESC);
