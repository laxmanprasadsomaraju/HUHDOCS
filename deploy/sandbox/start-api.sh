#!/bin/bash
export DATABASE_URL=postgres://wigmore:wigmore@localhost:5432/wigmore STORAGE_DIR=/tmp/wstore RUST_LOG=info
export GOTENBERG_URL=http://localhost:3001 PDF_RENDERER=gotenberg NO_PROXY=localhost,127.0.0.1 no_proxy=localhost,127.0.0.1
export COLLAB_SECRET=dev-collab-secret-0123456789 COLLAB_PUBLIC_URL=ws://localhost:1234
export MAIL_TRANSPORT=smtp SMTP_HOST=127.0.0.1 SMTP_PORT=1025 SMTP_TLS=none MAIL_FROM="Wigmore Doc <no-reply@wigmore.local>"
# Local demo/e2e only: provider contract mock + test OAuth apps (never in production; preflight refuses it)
if [ "${MOCK_PROVIDERS:-1}" = "1" ]; then
  for p in $(pgrep -f "mock-providers/server[.]mjs 4545"); do kill $p; done; setsid -f sh -c "exec node /workspace/work/wigmore-doc/scripts/mock-providers/server.mjs 4545 > /tmp/mock.log 2>&1 < /dev/null"
  export INTEGRATIONS_MOCK_BASE=http://127.0.0.1:4545 OAUTH_REDIRECT_URI=http://localhost:3000/api/v1/integrations/oauth/callback
  for p in HUBSPOT SALESFORCE PIPEDRIVE ZOHO GOOGLE MICROSOFT DROPBOX SLACK QUICKBOOKS XERO; do export ${p}_CLIENT_ID=demo-${p,,} ${p}_CLIENT_SECRET=demo-secret-${p,,}; done
  export SLACK_SIGNING_SECRET=demo-slack-signing SMS_PROVIDER=twilio TWILIO_ACCOUNT_SID=AC0123456789abcdef TWILIO_AUTH_TOKEN=demo TWILIO_FROM=+15005550006 STRIPE_IDENTITY_KEY=sk_test_mock
fi
# Subscription billing against stripe-mock (contract only; no Stripe account involved) + marketing site origin
pgrep -f "stripe-mock -http-port 12111" >/dev/null || setsid -f sh -c "exec /workspace/cache/bin/stripe-mock -http-port 12111 -https-port 12112 > /tmp/stripe-mock.log 2>&1 < /dev/null"
export BILLING_STRIPE_SECRET_KEY=sk_test_mock BILLING_STRIPE_API_BASE=http://127.0.0.1:12111 BILLING_STRIPE_WEBHOOK_SECRET=whsec_local_dev PUBLIC_SITE_URL=http://localhost:4100 SUPPORT_INBOX=support@wigmore.local
# Self-hosted model (deploy/sandbox/start-llm.sh) when it is running
curl -sf -m 2 localhost:8090/health >/dev/null && export AI_SELF_HOSTED_URL=http://127.0.0.1:8090/v1 AI_SELF_HOSTED_MODEL=qwen2.5-0.5b-instruct
for p in $(pgrep -f "^/workspace/cache/wigmore-api-bin serve"); do kill $p; done; for i in 1 2 3 4 5 6 7 8 9 10; do pgrep -f "^/workspace/cache/wigmore-api-bin serve" >/dev/null || break; sleep 0.5; done
cp ${CARGO_TARGET_DIR:-/tmp/wt}/debug/wigmore-api /workspace/cache/wigmore-api-bin
cd /workspace/work/wigmore-doc/backend
setsid -f sh -c "exec /workspace/cache/wigmore-api-bin serve > /tmp/api.log 2>&1 < /dev/null"
