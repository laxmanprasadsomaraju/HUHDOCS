#!/usr/bin/env bash
# Wigmore Doc backup: consistent PostgreSQL dump (custom format) + file storage archive + SHA-256 manifest.
# Usage: DATABASE_URL=postgres://… STORAGE_DIR=./storage ./scripts/backup.sh [out_dir]
set -euo pipefail
OUT=${1:-./backups}; TS=$(date -u +%Y%m%dT%H%M%SZ); DIR="$OUT/wigmore-$TS"; mkdir -p "$DIR"
pg_dump --format=custom --no-owner --file "$DIR/db.dump" "${DATABASE_URL:?DATABASE_URL required}"
tar -C "${STORAGE_DIR:-./storage}" -czf "$DIR/storage.tar.gz" .
( cd "$DIR" && sha256sum db.dump storage.tar.gz > MANIFEST.sha256 )
echo "$DIR"
