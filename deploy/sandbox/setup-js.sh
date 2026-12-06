#!/bin/bash
exec > /tmp/setup-js.log 2>&1
mkdir -p /tmp/wfe /tmp/wcollab
rsync -a --exclude node_modules --exclude .next /workspace/work/wigmore-doc/frontend/ /tmp/wfe/
cd /tmp/wfe && pnpm config set fetch-timeout 900000 && pnpm install --reporter=silent && npx playwright install chromium firefox webkit
rsync -a --exclude node_modules /workspace/work/wigmore-doc/collab-server/ /tmp/wcollab/ && cd /tmp/wcollab && npm install --silent && npm install --silent --no-save @hocuspocus/provider ws
echo JS_DONE
