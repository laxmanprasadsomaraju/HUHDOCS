#!/usr/bin/env bash
# Validates a running `docker compose up` stack end to end. Exit code 0 only if every check passes.
set -uo pipefail
API=${API:-http://localhost:8080}; MAIL=${MAIL:-http://localhost:8025}; PASS=0; FAIL=0
ok(){ echo "PASS  $1"; PASS=$((PASS+1)); }; bad(){ echo "FAIL  $1"; FAIL=$((FAIL+1)); }
j(){ python3 -c "import sys,json;print(json.load(sys.stdin)$1)"; }
curl -fsS "$API/health/ready" | grep -q '"ready"' && ok "API ready" || bad "API ready"
EMAIL="validate$(date +%s)@example.test"; PW="Validate-Stack-2026!"
TOKEN=$(curl -fsS -X POST "$API/api/v1/auth/register" -H 'content-type: application/json' -d "{\"email\":\"$EMAIL\",\"name\":\"Validator\",\"organization\":\"Validation Org\",\"password\":\"$PW\",\"accept_terms\":true}" | j "['token']")
[ -n "$TOKEN" ] && ok "register (migrations applied)" || bad "register"
AUTH="authorization: Bearer $TOKEN"
printf '\x89PNG\r\n\x1a\n0000IHDR' > /tmp/v.png
URL=$(curl -fsS -X POST "$API/api/v1/assets" -H "$AUTH" -F file=@/tmp/v.png | j "['url']") && ok "upload to object storage" || bad "upload to object storage"
curl -fsS "$API$URL" -H "$AUTH" | cmp -s - /tmp/v.png && ok "download matches upload" || bad "download matches upload"
printf 'X5O!P%%@AP[4\\PZX54(P^)7CC)7}$EICAR-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*' > /tmp/eicar.pdf
CODE=$(curl -s -o /tmp/eicar.out -w '%{http_code}' -X POST "$API/api/v1/documents/upload" -H "$AUTH" -F file=@/tmp/eicar.pdf)
[ "$CODE" = "400" ] && ok "EICAR rejected by live ClamAV ($CODE)" || bad "EICAR rejected ($CODE)"
DOC=$(curl -fsS -X POST "$API/api/v1/documents" -H "$AUTH" -H 'content-type: application/json' -d '{"title":"Validation"}' | j "['id']")
curl -fsS -D /tmp/h.txt -o /tmp/v.pdf "$API/api/v1/documents/$DOC/export.pdf" -H "$AUTH" && grep -qi 'x-wigmore-renderer: gotenberg' /tmp/h.txt && ok "PDF rendered by Gotenberg" || bad "PDF rendered by Gotenberg"
curl -fsS "$MAIL/api/v1/info" >/dev/null && ok "Mailpit API" || bad "Mailpit API"
curl -s -o /dev/null http://localhost:1234; [ $? -ne 7 ] && ok "collaboration server listening" || bad "collaboration server listening"
if [ "${RESTART_TEST:-1}" = "1" ]; then
  docker compose restart api worker >/dev/null 2>&1; for i in $(seq 1 30); do curl -fs "$API/health/ready" >/dev/null && break; sleep 2; done
  curl -fsS "$API$URL" -H "$AUTH" | cmp -s - /tmp/v.png && ok "file persists across restart" || bad "file persists across restart"
  docker compose stop clamav >/dev/null 2>&1; sleep 3
  CODE=$(curl -s -o /dev/null -w '%{http_code}' -X POST "$API/api/v1/assets" -H "$AUTH" -F file=@/tmp/v.png)
  [ "$CODE" = "400" ] && ok "fail-closed when ClamAV is down ($CODE)" || bad "fail-closed when ClamAV is down ($CODE)"
  docker compose start clamav >/dev/null 2>&1
fi
echo "passed=$PASS failed=$FAIL"; [ "$FAIL" = 0 ]
