#!/usr/bin/env bash
# Restore a backup made by backup.sh into an EMPTY database and storage directory.
# Encrypted backups (*.gpg) are decrypted with the gpg keyring or BACKUP_PASSPHRASE_FILE.
# Usage: DATABASE_URL=postgres://…/target STORAGE_DIR=./storage ./scripts/restore.sh backups/wigmore-<ts>
set -euo pipefail
DIR=${1:?backup dir}; ( cd "$DIR" && sha256sum -c --quiet MANIFEST.sha256 )
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
dec() { if [ -f "$DIR/$1.gpg" ]; then if [ -n "${BACKUP_PASSPHRASE_FILE:-}" ]; then gpg --batch --yes --pinentry-mode loopback --passphrase-file "$BACKUP_PASSPHRASE_FILE" -o "$TMP/$1" -d "$DIR/$1.gpg" 2>/dev/null; else gpg --batch --yes -o "$TMP/$1" -d "$DIR/$1.gpg" 2>/dev/null; fi; else cp "$DIR/$1" "$TMP/$1"; fi; }
dec db.dump; dec storage.tar.gz
pg_restore --no-owner --exit-on-error --dbname "${DATABASE_URL:?}" "$TMP/db.dump"
mkdir -p "${STORAGE_DIR:-./storage}"; tar -C "${STORAGE_DIR:-./storage}" -xzf "$TMP/storage.tar.gz"
echo "restored from $DIR"
