#!/bin/bash
cd /tmp/wfe && export NO_PROXY=localhost,127.0.0.1 HTTP_PROXY= HTTPS_PROXY= http_proxy= https_proxy= MAILPIT_URL=http://localhost:8025
npx playwright test --reporter=line --workers=${PW_WORKERS:-1} "$@" > /tmp/pw-full.log 2>&1; echo "EXIT $?" >> /tmp/pw-full.log
