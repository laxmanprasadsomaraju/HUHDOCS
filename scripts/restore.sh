#!/usr/bin/env bash
# Restore a backup made by backup.sh into an EMPTY database and storage directory.
# Usage: DATABASE_URL=postgres://…/target STORAGE_DIR=./storage ./scripts/restore.sh backups/wigmore-<ts>
set -euo pipefail
DIR=${1:?backup dir}; ( cd "$DIR" && sha256sum -c MANIFEST.sha256 )
pg_restore --no-owner --exit-on-error --dbname "${DATABASE_URL:?}" "$DIR/db.dump"
mkdir -p "${STORAGE_DIR:-./storage}"; tar -C "${STORAGE_DIR:-./storage}" -xzf "$DIR/storage.tar.gz"
echo "restored from $DIR — run: wigmore-api serve, then GET /api/v1/settings/audit/verify per org"
