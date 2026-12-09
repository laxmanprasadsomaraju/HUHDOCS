#!/usr/bin/env bash
# Wigmore Doc backup: consistent PostgreSQL dump (custom format) + file storage archive + SHA-256 manifest,
# optionally encrypted with GnuPG (AES-256):
#   BACKUP_GPG_RECIPIENT=ops@example.com   → public-key encryption (recommended: private key kept offline)
#   BACKUP_PASSPHRASE_FILE=/run/secrets/x   → symmetric AES-256 with a passphrase file
# Usage: DATABASE_URL=postgres://… STORAGE_DIR=./storage ./scripts/backup.sh [out_dir]
set -euo pipefail
OUT=${1:-./backups}; TS=$(date -u +%Y%m%dT%H%M%SZ); DIR="$OUT/wigmore-$TS"; mkdir -p "$DIR"; chmod 700 "$DIR"
pg_dump --format=custom --no-owner --file "$DIR/db.dump" "${DATABASE_URL:?DATABASE_URL required}"
tar -C "${STORAGE_DIR:-./storage}" -czf "$DIR/storage.tar.gz" .
enc() { if [ -n "${BACKUP_GPG_RECIPIENT:-}" ]; then gpg --batch --yes --trust-model always --cipher-algo AES256 -r "$BACKUP_GPG_RECIPIENT" -o "$1.gpg" -e "$1"; shred -u "$1" 2>/dev/null || rm -f "$1";
  elif [ -n "${BACKUP_PASSPHRASE_FILE:-}" ]; then gpg --batch --yes --pinentry-mode loopback --passphrase-file "$BACKUP_PASSPHRASE_FILE" --symmetric --cipher-algo AES256 -o "$1.gpg" "$1"; shred -u "$1" 2>/dev/null || rm -f "$1"; fi; }
enc "$DIR/db.dump"; enc "$DIR/storage.tar.gz"
( cd "$DIR" && sha256sum db.dump* storage.tar.gz* > MANIFEST.sha256 )
echo "$DIR"
