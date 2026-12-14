-- Phase 4: SaaS subscription billing (platform billing; separate from customer payments
-- collected through commercial documents, which stay in `payments`).

-- Plans are synced from config/pricing.json at startup (billing::sync_plans); these rows are
-- placeholders so foreign keys hold before the first sync.
ALTER TABLE plans ADD COLUMN IF NOT EXISTS annual_price_eur NUMERIC(12,2);
ALTER TABLE plans ADD COLUMN IF NOT EXISTS public BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE plans ADD COLUMN IF NOT EXISTS sort INT NOT NULL DEFAULT 0;
INSERT INTO plans (id, name, monthly_price_eur, max_users, max_documents_per_month, max_storage_mb, ai_credits_per_month, features)
VALUES ('starter','Starter',19,100000,1000000,10240,0,'{}'), ('growth','Growth',49,100000,1000000,10240,300,'{}')
ON CONFLICT (id) DO NOTHING;

CREATE TABLE subscriptions (
  org_id UUID PRIMARY KEY REFERENCES organizations(id) ON DELETE CASCADE,
  plan_id TEXT NOT NULL REFERENCES plans(id),
  billing_interval TEXT NOT NULL DEFAULT 'monthly' CHECK (billing_interval IN ('monthly','annual')),
  status TEXT NOT NULL CHECK (status IN ('trialing','active','past_due','unpaid','canceled','incomplete','incomplete_expired','paused','internal')),
  seats INT NOT NULL DEFAULT 1 CHECK (seats >= 1),
  trial_ends_at TIMESTAMPTZ,
  current_period_end TIMESTAMPTZ,
  cancel_at_period_end BOOLEAN NOT NULL DEFAULT false,
  canceled_at TIMESTAMPTZ,
  grace_until TIMESTAMPTZ,              -- read/write access kept until here after a failed payment
  provider TEXT NOT NULL DEFAULT 'stripe',
  provider_customer_id TEXT UNIQUE,
  provider_subscription_id TEXT UNIQUE,
  discount_code TEXT,
  founding BOOLEAN NOT NULL DEFAULT false,
  tax_country TEXT,
  tax_id TEXT,                           -- customer VAT number (reverse charge handled by provider tax config)
  last_event_at TIMESTAMPTZ,             -- created time of the newest provider event applied (out-of-order guard)
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Every provider webhook event, stored once (idempotency) with its processing outcome.
CREATE TABLE billing_events (
  id TEXT PRIMARY KEY,                   -- provider event id (evt_...)
  provider TEXT NOT NULL DEFAULT 'stripe',
  type TEXT NOT NULL,
  org_id UUID REFERENCES organizations(id) ON DELETE SET NULL,
  event_created TIMESTAMPTZ NOT NULL,
  payload JSONB NOT NULL,
  outcome TEXT NOT NULL DEFAULT 'pending', -- applied | ignored_stale | ignored_unknown | error
  error TEXT,
  received_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX billing_events_org ON billing_events (org_id, received_at DESC);

CREATE TABLE billing_invoices (
  id TEXT PRIMARY KEY,                   -- provider invoice id
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  number TEXT,
  status TEXT NOT NULL,
  currency TEXT NOT NULL DEFAULT 'eur',
  amount_due_cents BIGINT NOT NULL DEFAULT 0,
  amount_paid_cents BIGINT NOT NULL DEFAULT 0,
  tax_cents BIGINT NOT NULL DEFAULT 0,
  hosted_invoice_url TEXT,
  invoice_pdf TEXT,
  period_start TIMESTAMPTZ,
  period_end TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX billing_invoices_org ON billing_invoices (org_id, created_at DESC);

-- Configurable discounts (promotion codes). Mirrored to the provider as coupons on first use.
CREATE TABLE billing_discounts (
  code TEXT PRIMARY KEY,
  percent_off NUMERIC(5,2) NOT NULL CHECK (percent_off > 0 AND percent_off <= 100),
  duration_months INT,                   -- NULL = forever
  max_redemptions INT,
  redeemed INT NOT NULL DEFAULT 0,
  founding BOOLEAN NOT NULL DEFAULT false,
  active BOOLEAN NOT NULL DEFAULT true,
  provider_coupon_id TEXT,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Existing organisations keep working exactly as before: internal (not billed) subscriptions on
-- their current plan. New registrations get a 14-day Growth trial (billing::start_trial).
INSERT INTO subscriptions (org_id, plan_id, status, seats)
SELECT id, plan_id, 'internal', greatest(1, (SELECT count(*) FROM memberships m WHERE m.org_id = o.id))::int FROM organizations o
ON CONFLICT DO NOTHING;
