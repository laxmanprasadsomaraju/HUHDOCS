-- Direct emails with To/CC/BCC, journey orchestration (multi-step programs with waits, branches,
-- send windows, throttling, recurring participant sync, per-company overrides) and per-company
-- workflow scoping and parameters.

ALTER TABLE email_campaigns ADD COLUMN IF NOT EXISTS kind TEXT NOT NULL DEFAULT 'broadcast';
DO $$ BEGIN
  ALTER TABLE email_campaigns ADD CONSTRAINT email_campaigns_kind_chk CHECK (kind IN ('broadcast','direct','journey'));
EXCEPTION WHEN duplicate_object THEN NULL; END $$;
ALTER TABLE email_campaigns ADD COLUMN IF NOT EXISTS to_emails TEXT[] NOT NULL DEFAULT '{}';
ALTER TABLE email_campaigns ADD COLUMN IF NOT EXISTS cc_emails TEXT[] NOT NULL DEFAULT '{}';
ALTER TABLE email_campaigns ADD COLUMN IF NOT EXISTS bcc_emails TEXT[] NOT NULL DEFAULT '{}';
ALTER TABLE email_campaigns ADD COLUMN IF NOT EXISTS journey_id UUID;
ALTER TABLE email_campaigns ADD COLUMN IF NOT EXISTS journey_step TEXT;
CREATE UNIQUE INDEX IF NOT EXISTS email_campaigns_journey_step ON email_campaigns (journey_id, journey_step) WHERE journey_id IS NOT NULL;

ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS to_extra TEXT[] NOT NULL DEFAULT '{}';
ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS cc TEXT[] NOT NULL DEFAULT '{}';
ALTER TABLE outbox_emails ADD COLUMN IF NOT EXISTS bcc TEXT[] NOT NULL DEFAULT '{}';

CREATE TABLE IF NOT EXISTS journeys (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','scheduled','active','paused','completed','archived')),
  audience JSONB NOT NULL DEFAULT '{"tags":[],"match":"any","contact_ids":[],"company_ids":[],"all_contacts":false,"consent":"marketing"}',
  steps JSONB NOT NULL DEFAULT '[]',
  settings JSONB NOT NULL DEFAULT '{}',
  company_overrides JSONB NOT NULL DEFAULT '{}',
  brand_kit_id UUID REFERENCES brand_kits(id) ON DELETE SET NULL,
  theme TEXT NOT NULL DEFAULT 'classic',
  from_name TEXT NOT NULL DEFAULT '',
  reply_to TEXT,
  tags TEXT[] NOT NULL DEFAULT '{}',
  starts_at TIMESTAMPTZ,
  last_synced_at TIMESTAMPTZ,
  next_sync_at TIMESTAMPTZ,
  published_at TIMESTAMPTZ,
  created_by UUID REFERENCES users(id) ON DELETE SET NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS journeys_org ON journeys (org_id, status);

CREATE TABLE IF NOT EXISTS journey_participants (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  journey_id UUID NOT NULL REFERENCES journeys(id) ON DELETE CASCADE,
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  contact_id UUID REFERENCES contacts(id) ON DELETE SET NULL,
  company_id UUID,
  email TEXT NOT NULL,
  name TEXT NOT NULL DEFAULT '',
  state TEXT NOT NULL DEFAULT 'active' CHECK (state IN ('active','waiting','completed','exited','failed')),
  current_step TEXT,
  next_run_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  wait_until TIMESTAMPTZ,
  exit_reason TEXT,
  entered_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  finished_at TIMESTAMPTZ,
  UNIQUE (journey_id, email)
);
CREATE INDEX IF NOT EXISTS jp_due ON journey_participants (next_run_at) WHERE state IN ('active','waiting');
CREATE INDEX IF NOT EXISTS jp_journey ON journey_participants (journey_id, state);

CREATE TABLE IF NOT EXISTS journey_events (
  id BIGSERIAL PRIMARY KEY,
  journey_id UUID NOT NULL REFERENCES journeys(id) ON DELETE CASCADE,
  participant_id UUID REFERENCES journey_participants(id) ON DELETE CASCADE,
  step_id TEXT,
  kind TEXT NOT NULL,
  detail JSONB NOT NULL DEFAULT '{}',
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS je_journey ON journey_events (journey_id, created_at);
CREATE INDEX IF NOT EXISTS je_participant ON journey_events (participant_id, id);

-- Per-company workflow scope and parameters ("set once, vary per company")
ALTER TABLE workflows ADD COLUMN IF NOT EXISTS scope_company_ids UUID[] NOT NULL DEFAULT '{}';
ALTER TABLE workflows ADD COLUMN IF NOT EXISTS params JSONB NOT NULL DEFAULT '{}';
ALTER TABLE workflows ADD COLUMN IF NOT EXISTS company_params JSONB NOT NULL DEFAULT '{}';

-- Send-window arithmetic in the database's tz database (IANA names, DST-correct).
-- Returns `ts` if it falls inside the window, otherwise the next opening (NULL if no day set).
CREATE OR REPLACE FUNCTION wd_next_window(ts TIMESTAMPTZ, tz TEXT, days INT[], start_t TIME, end_t TIME) RETURNS TIMESTAMPTZ AS $$
DECLARE local_d DATE; d DATE; open_ts TIMESTAMPTZ; close_ts TIMESTAMPTZ; i INT;
BEGIN
  IF days IS NULL OR cardinality(days) = 0 THEN RETURN ts; END IF;
  local_d := (ts AT TIME ZONE tz)::date;
  FOR i IN 0..8 LOOP
    d := local_d + i;
    IF extract(isodow FROM d)::int = ANY(days) THEN
      open_ts := (d + start_t) AT TIME ZONE tz; close_ts := (d + end_t) AT TIME ZONE tz;
      IF ts < open_ts THEN RETURN open_ts; END IF;
      IF ts < close_ts THEN RETURN ts; END IF;
    END IF;
  END LOOP;
  RETURN NULL;
END $$ LANGUAGE plpgsql STABLE;

-- Next run of a daily (weekday NULL) or weekly (weekday 1..7) schedule at local time `at_t`, after `ts`.
CREATE OR REPLACE FUNCTION wd_next_schedule(ts TIMESTAMPTZ, tz TEXT, at_t TIME, weekday INT) RETURNS TIMESTAMPTZ AS $$
DECLARE local_d DATE; d DATE; cand TIMESTAMPTZ; i INT;
BEGIN
  local_d := (ts AT TIME ZONE tz)::date;
  FOR i IN 0..8 LOOP
    d := local_d + i;
    IF weekday IS NULL OR extract(isodow FROM d)::int = weekday THEN
      cand := (d + at_t) AT TIME ZONE tz;
      IF cand > ts THEN RETURN cand; END IF;
    END IF;
  END LOOP;
  RETURN ts + interval '1 day';
END $$ LANGUAGE plpgsql STABLE;
