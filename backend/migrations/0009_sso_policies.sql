-- Phase 3: enterprise SSO (OIDC + SAML 2.0), JIT provisioning, enforcement, security policies
CREATE TABLE IF NOT EXISTS sso_connections (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL UNIQUE REFERENCES organizations(id) ON DELETE CASCADE,
  protocol TEXT NOT NULL CHECK (protocol IN ('oidc','saml')),
  domains TEXT[] NOT NULL DEFAULT '{}',
  enforced BOOLEAN NOT NULL DEFAULT false,
  jit_provisioning BOOLEAN NOT NULL DEFAULT true,
  default_role TEXT NOT NULL DEFAULT 'member' CHECK (default_role IN ('admin','manager','member','viewer')),
  oidc_issuer TEXT, oidc_client_id TEXT, oidc_client_secret_enc TEXT,
  saml_idp_metadata TEXT, saml_idp_entity_id TEXT,
  last_login_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS sso_connections_domains ON sso_connections USING gin (domains);
CREATE TABLE IF NOT EXISTS sso_states (
  state TEXT PRIMARY KEY,
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  protocol TEXT NOT NULL,
  nonce TEXT, code_verifier_enc TEXT, request_id TEXT,
  return_to TEXT NOT NULL DEFAULT '/',
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE IF NOT EXISTS sso_identities (
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  subject TEXT NOT NULL,
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  last_login_at TIMESTAMPTZ,
  PRIMARY KEY (org_id, subject)
);
-- security policies per organisation
ALTER TABLE organizations ADD COLUMN IF NOT EXISTS security_policy JSONB NOT NULL DEFAULT '{}';
ALTER TABLE sessions ADD COLUMN IF NOT EXISTS via_sso BOOLEAN NOT NULL DEFAULT false;
