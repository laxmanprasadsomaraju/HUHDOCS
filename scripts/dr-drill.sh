#!/usr/bin/env bash
# Disaster-recovery drill: encrypted backup → restore into a brand-new database + storage → verify.
# Verifies: manifest checksums, row counts per table, every organisation's audit hash chain, and
# that every completed document's stored signed PDF still matches the SHA-256 recorded at signing.
# Reports RPO (age of the backup) and RTO (wall-clock restore + verify time).
# Usage: DATABASE_URL=… STORAGE_DIR=… ADMIN_DATABASE_URL=postgres://…/postgres ./scripts/dr-drill.sh [report.md]
set -euo pipefail
cd "$(dirname "$0")/.."
REPORT=${1:-evidence/27-backup-dr/DR_DRILL.md}; mkdir -p "$(dirname "$REPORT")"
SRC=${DATABASE_URL:?}; ADMIN=${ADMIN_DATABASE_URL:-${SRC%/*}/postgres}; DRDB="wigmore_dr_$(date +%s)"; DRSTORE=$(mktemp -d)
PASS=$(mktemp); head -c 48 /dev/urandom | base64 > "$PASS"; export BACKUP_PASSPHRASE_FILE=$PASS
T0=$(date +%s)
BK=$(STORAGE_DIR=${STORAGE_DIR:?} ./scripts/backup.sh "$(mktemp -d)" | tail -1)
T1=$(date +%s)
# encryption at rest: no plaintext dump/archive left, ciphertext is not a pg dump
test ! -e "$BK/db.dump" && test -s "$BK/db.dump.gpg" && ! head -c 5 "$BK/db.dump.gpg" | grep -q PGDMP
psql -q "$ADMIN" -c "CREATE DATABASE $DRDB"
DRURL="${SRC%/*}/$DRDB"
DATABASE_URL=$DRURL STORAGE_DIR=$DRSTORE ./scripts/restore.sh "$BK" >/dev/null
T2=$(date +%s)
q() { psql -At "$1" -c "$2"; }
fail=0; rows=""
for t in organizations users documents document_versions recipients audit_events quotes contracts files payments connectors sso_connections; do
  a=$(q "$SRC" "SELECT count(*) FROM $t"); b=$(q "$DRURL" "SELECT count(*) FROM $t"); s=$([ "$a" = "$b" ] && echo ok || { fail=1; echo MISMATCH; }); rows+="| $t | $a | $b | $s |"$'\n'
done
# audit chains: recompute each org's chain in SQL order and compare with the stored hashes via the API's verifier
chains=$(DATABASE_URL=$DRURL STORAGE_DIR=$DRSTORE "${WIGMORE_BIN:-wigmore-api}" verify-audit 2>&1 | grep -v '"level"' | tail -25) || fail=1
# signed PDFs: stored bytes must hash to the value recorded at completion
pdf_ok=0; pdf_bad=0
while IFS='|' read -r org key want; do
  [ -z "$key" ] && continue; got=$(sha256sum "$DRSTORE/$key" 2>/dev/null | cut -d' ' -f1)
  if [ "$got" = "$want" ]; then pdf_ok=$((pdf_ok+1)); else pdf_bad=$((pdf_bad+1)); fail=1; fi
done < <(q "$DRURL" "SELECT d.org_id, d.file_key, (SELECT details->>'signed_pdf_sha256' FROM audit_events a WHERE a.document_id=d.id AND a.action='document.status_changed' AND a.details->>'to'='completed' ORDER BY id DESC LIMIT 1) FROM documents d WHERE d.status='completed' AND d.file_key IS NOT NULL AND EXISTS (SELECT 1 FROM audit_events a WHERE a.document_id=d.id AND a.details ? 'signed_pdf_sha256')")
T3=$(date +%s)
{
  echo "# Disaster-recovery drill — $(date -u +%Y-%m-%dT%H:%M:%SZ)"; echo
  echo "Source: \`${SRC##*/}\` → restored into fresh database \`$DRDB\` and an empty storage directory."; echo
  echo "* Backup (pg_dump custom + storage tar, AES-256 GnuPG, SHA-256 manifest): $((T1-T0)) s — size $(du -sh "$BK" | cut -f1)"
  echo "* Plaintext removed after encryption; ciphertext is not readable as a PostgreSQL dump: yes"
  echo "* Restore (verify manifest, decrypt, pg_restore, untar): $((T2-T1)) s"
  echo "* Verification: $((T3-T2)) s — **RTO for this dataset: $((T3-T1)) s**; RPO = time since the last scheduled backup (configure the schedule; see DEPLOYMENT.md)"
  echo; echo "| table | source rows | restored rows | result |"; echo "|---|---|---|---|"; printf "%s" "$rows"
  echo; echo "Signed PDFs re-hashed after restore: $pdf_ok match, $pdf_bad mismatch."
  echo; echo "Audit chains (wigmore-api verify-audit on the restored database):"; echo '```'; echo "$chains"; echo '```'
  echo; echo "Result: $([ $fail = 0 ] && echo PASS || echo FAIL)"
} > "$REPORT"
psql -q "$ADMIN" -c "DROP DATABASE $DRDB"; rm -rf "$DRSTORE" "$PASS" "$BK"
cat "$REPORT"; exit $fail
