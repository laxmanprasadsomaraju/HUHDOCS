#!/bin/bash
# Static validation of the compose files (no daemon needed): interpolation, required variables,
# secrets wiring, profiles. Writes evidence to evidence/phase4/deploy/.
set -u
cd "$(dirname "$0")/.."
DC=${DOCKER_COMPOSE:-docker compose}
out=evidence/phase4/deploy; mkdir -p "$out"
log="$out/compose-config-$(date -u +%Y%m%dT%H%M%SZ).log"
{
  echo "git: $(git rev-parse --short HEAD) $(date -u)"; $DC version
  tmp=$(mktemp -d); cp deploy/production/prod.env.example "$tmp/prod.env"
  created=(); for f in postgres_password database_url credentials_key collab_secret payment_webhook_secret s3_secret_key smtp_password mail_api_key billing_stripe_secret_key billing_stripe_webhook_secret backup_passphrase; do
    [ -f deploy/production/secrets/$f.txt ] || { echo placeholder > deploy/production/secrets/$f.txt; created+=($f); }; done
  echo "## production config"; $DC -f deploy/production/docker-compose.prod.yml --env-file "$tmp/prod.env" --profile monitoring config -q && echo "PASS production compose valid"
  echo "## services"; $DC -f deploy/production/docker-compose.prod.yml --env-file "$tmp/prod.env" --profile monitoring config --services | sort | tr '\n' ' '; echo
  echo "## required variable enforcement"; for v in APP_DOMAIN ACME_EMAIL S3_BUCKET MAIL_TRANSPORT; do grep -v "^$v=" "$tmp/prod.env" > "$tmp/bad.env"; if $DC -f deploy/production/docker-compose.prod.yml --env-file "$tmp/bad.env" config -q 2>/dev/null; then echo "FAIL missing $v accepted"; else echo "PASS missing $v rejected"; fi; done
  echo "## no published database/internal ports"; $DC -f deploy/production/docker-compose.prod.yml --env-file "$tmp/prod.env" config --format json | python3 -c "
import json,sys; c=json.load(sys.stdin)
pub={n:[p.get('published') for p in s.get('ports',[])] for n,s in c['services'].items() if s.get('ports')}
print('published:', pub); print('PASS only proxy publishes ports' if set(pub)=={'proxy'} else 'FAIL unexpected published ports')
print('PASS backend network internal' if c['networks']['backend'].get('internal') else 'FAIL backend not internal')
bad=[n for n,s in c['services'].items() if any(':latest' in (s.get('image') or '') for _ in [0])]
print('PASS no :latest images' if not bad else 'FAIL latest: '+','.join(bad))"
  for f in "${created[@]}"; do rm -f deploy/production/secrets/$f.txt; done; rm -rf "$tmp"
} 2>&1 | tee "$log"
