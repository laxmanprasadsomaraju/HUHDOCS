#!/bin/sh
# Backup sidecar: encrypted pg_dump on an interval, retention pruning, and a restore-readability
# check of each new file (gpg decrypt + pg_restore --list). Object storage is backed up by the
# bucket's own versioning/replication (see docs/PHASE4_DEPLOYMENT_VERIFICATION.md).
set -eu
apk add --no-cache gnupg >/dev/null 2>&1 || true
export PGPASSWORD="$(cat "$PGPASSWORD_FILE")"
PASS="$BACKUP_PASSPHRASE_FILE"
while true; do
  ts=$(date -u +%Y%m%dT%H%M%SZ); f="$BACKUP_DIR/wigmore-$ts.dump.gpg"
  if pg_dump -Fc wigmore | gpg --batch --yes --pinentry-mode loopback --passphrase-file "$PASS" --symmetric --cipher-algo AES256 -o "$f.part"; then
    mv "$f.part" "$f"
    if gpg --batch --pinentry-mode loopback --passphrase-file "$PASS" -d "$f" 2>/dev/null | pg_restore --list >/dev/null; then
      sha256sum "$f" > "$f.sha256"; echo "{\"event\":\"backup_ok\",\"file\":\"$f\",\"bytes\":$(wc -c < "$f")}"
    else echo "{\"event\":\"backup_verify_failed\",\"file\":\"$f\"}"; fi
  else rm -f "$f.part"; echo "{\"event\":\"backup_failed\"}"; fi
  find "$BACKUP_DIR" -name 'wigmore-*.dump.gpg*' -mtime +"$BACKUP_RETENTION_DAYS" -delete
  sleep "$BACKUP_INTERVAL_SECONDS"
done
