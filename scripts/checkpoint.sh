#!/usr/bin/env bash
# Commit-safe checkpoint: writes a git bundle (all branches) outside the working tree.
# Usage: scripts/checkpoint.sh [backup-dir]   (default /workspace/backups/wigmore-doc)
set -euo pipefail
cd "$(dirname "$0")/.."
dest="${1:-/workspace/backups/wigmore-doc}"
mkdir -p "$dest"
if [ -n "$(git status --porcelain)" ]; then echo "refusing: uncommitted changes" >&2; exit 1; fi
rev=$(git rev-parse --short HEAD)
f="$dest/wigmore-doc-$(date -u +%Y%m%dT%H%M%SZ)-$rev.bundle"
git bundle create "$f" --all >/dev/null 2>&1
git bundle verify "$f" >/dev/null 2>&1 && echo "$f"
