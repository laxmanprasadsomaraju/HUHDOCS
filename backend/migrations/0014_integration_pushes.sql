-- Idempotent pushes to providers: one remote record per (org, provider, kind, local record).
-- Found by scripts/verify-integrations.mjs on 2026-12-15: pushing the same quote to Xero or
-- QuickBooks twice created two draft invoices.
CREATE TABLE IF NOT EXISTS integration_pushes (
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  provider TEXT NOT NULL,
  kind TEXT NOT NULL,
  local_id UUID NOT NULL,
  remote_id TEXT,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  completed_at TIMESTAMPTZ,
  PRIMARY KEY (org_id, provider, kind, local_id)
);
