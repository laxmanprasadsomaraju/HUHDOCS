#!/bin/sh
# Generate random production secrets into deploy/production/secrets/ (mode 600). Provider secrets
# (S3, SMTP/mail API, Stripe) cannot be generated: the script writes placeholders you must replace.
set -eu
d="$(dirname "$0")/../deploy/production/secrets"; mkdir -p "$d"; umask 077
rnd() { head -c 48 /dev/urandom | base64 | tr -d '/+=\n' | head -c "$1"; }
gen() { [ -s "$d/$1.txt" ] && { echo "keep  $1"; return; }; printf '%s' "$2" > "$d/$1.txt"; echo "wrote $1"; }
PG=$(rnd 32)
gen postgres_password "$PG"
gen database_url "postgres://wigmore:${PG}@postgres:5432/wigmore"
gen credentials_key "$(rnd 48)"
gen collab_secret "$(rnd 48)"
gen payment_webhook_secret "whsec_$(rnd 40)"
gen backup_passphrase "$(rnd 48)"
for p in s3_secret_key smtp_password mail_api_key billing_stripe_secret_key billing_stripe_webhook_secret; do gen "$p" "REPLACE_ME"; done
echo "Replace every REPLACE_ME file with the real provider secret before starting. Store backup_passphrase offline too: backups cannot be restored without it."
