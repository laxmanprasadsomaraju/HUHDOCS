#!/bin/bash
pkill -f "^/workspace/cache/bin/mailpit" ; sleep 1
setsid -f sh -c "exec /workspace/cache/bin/mailpit --smtp 0.0.0.0:1025 --listen 0.0.0.0:8025 --smtp-auth-accept-any --smtp-auth-allow-insecure --max 5000 > /tmp/mailpit.log 2>&1 < /dev/null"
