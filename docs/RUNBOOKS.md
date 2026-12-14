# Operational runbooks

Each alert in `deploy/production/monitoring/alerts.yml` links to a section here. Commands assume the
production compose project (`docker compose -f deploy/production/docker-compose.prod.yml --env-file prod.env …`,
abbreviated `dc`). Status: written for the Phase 4 production configuration; **not yet exercised on a
production host** (see PHASE4_DEPLOYMENT_VERIFICATION.md).

General rules: never delete customer data to recover service; take a backup before any manual data
change; record every incident (start, impact, actions, end) in the support queue as a `security` or
`bug` request so there is a written trail.

## api-down
1. `dc ps` — is `api` running/healthy? `dc logs --tail=200 api`.
2. `refusing to start: …` in the log = production preflight rejected the configuration. Fix the named
   setting (it lists every problem at once); do not bypass preflight.
3. Database: `dc exec postgres pg_isready -U wigmore`. If down, see *db-down*.
4. Restart: `dc up -d api`. If it crash-loops after a deploy, roll back: set `RELEASE` to the previous
   tag in `prod.env` and `dc up -d api worker`. Migrations are forward-only and additive in Phase 4;
   a rollback of code over a newer schema is safe for 0010/0011 (new tables/columns only).

## elevated-errors
1. `dc logs api | grep '"status":5'` — group by `route`; each line has `request_id`.
2. A single route → check its dependency (PDF → gotenberg, upload → clamav, AI → model endpoint,
   integrations → provider status pages).
3. `/health/ready` shows database, storage and renderer state.

## slow-requests
1. Check `wigmore_http_request_duration_seconds` by route; PDF render and large uploads are expected
   to be slower (see PERFORMANCE_REPORT.md for measured baselines).
2. Check DB pool (*db-pool*) and host CPU/memory (`docker stats`).

## worker-stalled
Emails, webhooks, workflow steps and signature finalisation run in `worker`.
1. `dc logs --tail=200 worker`. 2. `dc restart worker`.
3. Jobs are idempotent (keys per email/webhook/finalisation), so restarting never double-sends.

## job-backlog
1. `dc exec postgres psql -U wigmore -c "select kind, count(*) from jobs where status='queued' group by 1"`.
2. One kind dominating → check that dependency (SMTP/provider). Scale by running a second worker
   (`dc up -d --scale worker=2`; jobs use `FOR UPDATE SKIP LOCKED`).

## failed-jobs
`select id, kind, attempts, last_error from jobs where status='failed' order by id desc limit 50;`
Fix the cause, then requeue specific jobs: `update jobs set status='queued', attempts=0, run_at=now() where id in (...)`.

## email-failures
1. `select to_email, last_error from outbox_emails where status='failed' order by created_at desc limit 20;`
2. Provider dashboard (Postmark/SendGrid) for bounces/suppressions; check SPF/DKIM/DMARC for the
   sending domain (INTEGRATIONS_SETUP.md).

## billing-webhooks
Billing events that fail to apply can leave a customer wrongly read-only or wrongly unlocked.
1. `select id, type, error from billing_events where outcome='error' order by received_at desc;`
2. Fix the cause, then reconcile the organisation from the provider (source of truth):
   `POST /api/v1/billing/reconcile` as the org's billing admin, or ask the platform team to run it.
3. Never edit `subscriptions` by hand except to extend `grace_until` for a customer in good faith.

## integration-errors
`select provider, status, message from connector_sync_logs l join connectors c on c.id=l.connector_id where l.created_at > now() - interval '1 hour' and l.status='error';`
401/invalid_grant → customer must reconnect; 429 → provider rate limit (retries back off automatically);
5xx → provider incident.

## db-pool
Pool max is 20 per API process. Look for long queries: `select pid, now()-query_start, query from pg_stat_activity where state<>'idle' order by 2 desc;`

## db-down
1. `dc logs postgres`. Disk full is the most common cause (`df -h`).
2. Do not delete WAL files manually. Free disk elsewhere or grow the volume, then `dc up -d postgres`.

## restore-from-backup
Backups are written by the `backup` service (encrypted `pg_dump`, verified readable after writing).
1. Stop writers: `dc stop api worker collab`.
2. `gpg -d wigmore-<ts>.dump.gpg | pg_restore --clean --if-exists -d wigmore` (passphrase from the
   offline copy of `backup_passphrase`).
3. Run `wigmore-api migrate`, then `scripts/dr-drill.sh`-style checks: audit chain verification,
   document counts, signed PDF hashes.
4. Object storage: restore from bucket versioning to the same point in time.
5. Start services, verify `/health/ready`, post an incident note.

## credential-key-rotation
1. Generate a new key; keep the old one.
2. Set `CREDENTIALS_KEY` = new key, `CREDENTIALS_KEY_VERSION` = old version + 1,
   `CREDENTIALS_KEY_PREVIOUS` = `<old version>=<old key>`; restart api/worker.
3. `dc exec api wigmore-api rekey-credentials` (exit 3 if anything could not be decrypted).
4. When it reports 0 failures, remove `CREDENTIALS_KEY_PREVIOUS` and restart.

## security-incident
Contain first (revoke API keys/sessions, disable the integration, suspend the org via platform admin),
preserve evidence (logs, audit export — the audit chain is tamper-evident), then follow the incident
process in SECURITY_REPORT.md. Notification duties to customers/regulators require legal advice.
