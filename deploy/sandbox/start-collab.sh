#!/bin/bash
pkill -f "^node server.mjs" ; sleep 1
cd /tmp/wcollab && API_URL=http://localhost:8080 COLLAB_SECRET=dev-collab-secret-0123456789 COLLAB_PORT=1234 NO_PROXY=localhost,127.0.0.1 no_proxy=localhost,127.0.0.1 HTTP_PROXY= HTTPS_PROXY= http_proxy= https_proxy= setsid -f sh -c "exec node server.mjs > /tmp/collab.log 2>&1 < /dev/null"
