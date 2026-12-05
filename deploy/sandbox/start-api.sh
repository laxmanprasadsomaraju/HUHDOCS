#!/bin/bash
export DATABASE_URL=postgres://wigmore:wigmore@localhost:5432/wigmore STORAGE_DIR=/tmp/wstore RUST_LOG=info GOTENBERG_URL=http://localhost:3001 PDF_RENDERER=gotenberg NO_PROXY=localhost,127.0.0.1 no_proxy=localhost,127.0.0.1
pkill -f "wigmore-api serve" ; sleep 1
cd /workspace/work/wigmore-doc/backend
nohup /tmp/wt/debug/wigmore-api serve > /tmp/api.log 2>&1 &
