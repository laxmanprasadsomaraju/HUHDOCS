#!/bin/bash
export DATABASE_URL=postgres://wigmore:wigmore@localhost:5432/wigmore STORAGE_DIR=/tmp/wstore RUST_LOG=info
export GOTENBERG_URL=http://localhost:3001 PDF_RENDERER=gotenberg NO_PROXY=localhost,127.0.0.1 no_proxy=localhost,127.0.0.1
export COLLAB_SECRET=dev-collab-secret-0123456789 COLLAB_PUBLIC_URL=ws://localhost:1234
export MAIL_TRANSPORT=smtp SMTP_HOST=127.0.0.1 SMTP_PORT=1025 SMTP_TLS=none MAIL_FROM="Wigmore Doc <no-reply@wigmore.local>"
pkill -f "^/workspace/cache/wigmore-api-bin serve"; sleep 1
cp /tmp/wt/debug/wigmore-api /workspace/cache/wigmore-api-bin
cd /workspace/work/wigmore-doc/backend
setsid -f sh -c "exec /workspace/cache/wigmore-api-bin serve > /tmp/api.log 2>&1 < /dev/null"
