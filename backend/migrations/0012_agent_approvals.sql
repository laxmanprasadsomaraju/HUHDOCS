-- Phase 4: human approval of AI-agent actions with external effects (MCP "human" mode).
-- An agent (API key) requests approval for one exact payload; only a signed-in human (session,
-- never an API key) can approve; the approval expires and can be consumed once, for that payload only.
CREATE TABLE agent_approvals (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  requested_by UUID REFERENCES users(id) ON DELETE SET NULL,   -- user the API key acts as
  api_key_hint TEXT,
  tool TEXT NOT NULL,
  summary TEXT NOT NULL,
  payload_hash TEXT NOT NULL,                                  -- sha256 of the canonical tool arguments
  payload_preview JSONB NOT NULL DEFAULT '{}',
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','approved','rejected','consumed','expired')),
  decided_by UUID REFERENCES users(id) ON DELETE SET NULL,
  decided_at TIMESTAMPTZ,
  consumed_at TIMESTAMPTZ,
  expires_at TIMESTAMPTZ NOT NULL DEFAULT now() + interval '15 minutes',
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX agent_approvals_org ON agent_approvals (org_id, status, created_at DESC);
