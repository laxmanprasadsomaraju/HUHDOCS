#!/bin/bash
# Sync repo frontend → /tmp/wfe (fast local disk), rebuild, restart on :3000
set -e
rsync -a --exclude node_modules --exclude .next --exclude test-results --exclude playwright-report --exclude e2e/.auth /workspace/work/wigmore-doc/frontend/ /tmp/wfe/
cd /tmp/wfe && API_URL=http://localhost:8080 pnpm build > /tmp/web-build.log 2>&1 || { tail -30 /tmp/web-build.log; exit 1; }
pkill -f "next start" || true; pkill -f next-server || true; sleep 1
API_URL=http://localhost:8080 setsid -f sh -c 'exec pnpm start > /tmp/web.log 2>&1 < /dev/null'
sleep 4; curl -s -o /dev/null -w "web %{http_code}\n" localhost:3000/login
