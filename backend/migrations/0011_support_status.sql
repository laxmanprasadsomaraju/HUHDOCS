-- Phase 4: support requests (public contact/demo and in-app), admin issue tracking, and
-- service heartbeats feeding the live status page.
CREATE TABLE support_requests (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  number BIGSERIAL UNIQUE,
  org_id UUID REFERENCES organizations(id) ON DELETE SET NULL,
  user_id UUID REFERENCES users(id) ON DELETE SET NULL,
  kind TEXT NOT NULL CHECK (kind IN ('contact','demo','support','bug','billing','security')),
  name TEXT, email TEXT NOT NULL, company TEXT,
  subject TEXT NOT NULL, message TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','in_progress','waiting_on_customer','resolved','closed')),
  priority TEXT NOT NULL DEFAULT 'normal' CHECK (priority IN ('low','normal','high','urgent')),
  assignee TEXT,
  context JSONB NOT NULL DEFAULT '{}',
  source_ip TEXT,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX support_requests_status ON support_requests (status, created_at DESC);
CREATE INDEX support_requests_org ON support_requests (org_id, created_at DESC);
CREATE TABLE support_comments (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  request_id UUID NOT NULL REFERENCES support_requests(id) ON DELETE CASCADE,
  author TEXT NOT NULL,
  internal BOOLEAN NOT NULL DEFAULT false,
  body TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE service_heartbeats (
  name TEXT PRIMARY KEY,
  beat_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  info JSONB NOT NULL DEFAULT '{}'
);
