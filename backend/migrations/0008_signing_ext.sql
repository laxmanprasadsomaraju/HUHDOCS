-- Phase 3: signing extras (in-person, delegation/reassignment, SMS OTP, ID verification), template settings + roles, payment reminders
ALTER TABLE recipients DROP CONSTRAINT IF EXISTS recipients_auth_method_check;
ALTER TABLE recipients ADD CONSTRAINT recipients_auth_method_check CHECK (auth_method IN ('email_link','email_otp','access_code','sms_otp','id_verification'));
ALTER TABLE recipients ADD COLUMN IF NOT EXISTS in_person_host UUID;
ALTER TABLE recipients ADD COLUMN IF NOT EXISTS delegated_from JSONB;
ALTER TABLE recipients ADD COLUMN IF NOT EXISTS idv_session TEXT;
ALTER TABLE recipients ADD COLUMN IF NOT EXISTS template_role TEXT;
ALTER TABLE documents ADD COLUMN IF NOT EXISTS allow_delegation BOOLEAN NOT NULL DEFAULT true;
ALTER TABLE documents ADD COLUMN IF NOT EXISTS reminder_days INT NOT NULL DEFAULT 3;
ALTER TABLE templates ADD COLUMN IF NOT EXISTS settings JSONB NOT NULL DEFAULT '{}';
ALTER TABLE templates ADD COLUMN IF NOT EXISTS roles JSONB NOT NULL DEFAULT '[]';
ALTER TABLE payments ADD COLUMN IF NOT EXISTS last_reminder_at TIMESTAMPTZ;
ALTER TABLE payments ADD COLUMN IF NOT EXISTS reminder_count INT NOT NULL DEFAULT 0;
ALTER TABLE payments ADD COLUMN IF NOT EXISTS payer_email TEXT;
CREATE TABLE IF NOT EXISTS sms_messages (
  id BIGSERIAL PRIMARY KEY,
  org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  to_number TEXT NOT NULL,
  body_redacted TEXT NOT NULL,
  provider TEXT NOT NULL,
  provider_ref TEXT,
  status TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
