#!/bin/bash
# Re-creates the build/test environment after a sandbox reset. Everything durable lives on /workspace:
#   /workspace/cache/home/{.rustup,.cargo,.cache}  toolchain, pnpm store, Playwright browsers
#   /workspace/cache/gotenberg-rootfs              official gotenberg:8 filesystem
#   /workspace/cache/bin/mailpit                    Mailpit binary
# Usage: bash deploy/sandbox/bootstrap.sh   (idempotent; logs to /tmp/bootstrap.log)
set -x
exec > >(tee -a /tmp/bootstrap.log) 2>&1
H=/workspace/cache/home; mkdir -p $H
for d in .rustup .cargo .cache; do mkdir -p $H/$d; [ -L ~/$d ] || { rm -rf ~/$d; ln -s $H/$d ~/$d; }; done
export PATH=$HOME/.cargo/bin:$PATH
if ! command -v cargo >/dev/null; then
  curl -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path --default-toolchain stable --profile minimal
fi
if ! command -v psql >/dev/null; then
  sudo apt-get update -qq && sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq postgresql postgresql-contrib >/dev/null
fi
command -v cc >/dev/null && command -v rsync >/dev/null || sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq build-essential rsync pkg-config poppler-utils >/dev/null
# Phase 3: SAML (xmlsec via samael), fast linker
command -v mold >/dev/null && [ -f /usr/include/xmlsec1/xmlsec/xmlsec.h ] || sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq libxmlsec1-dev libxml2-dev libclang-dev clang xmlsec1 mold >/dev/null
sudo pg_ctlcluster 17 main start 2>/dev/null || sudo service postgresql start
sudo -u postgres psql -qc "DO \$\$BEGIN IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname='wigmore') THEN CREATE ROLE wigmore LOGIN SUPERUSER PASSWORD 'wigmore'; END IF; END\$\$;"
for db in wigmore wigmore_test; do sudo -u postgres psql -qtAc "SELECT 1 FROM pg_database WHERE datname='$db'" | grep -q 1 || sudo -u postgres createdb -O wigmore $db; done
mkdir -p /tmp/wstore
cp deploy/sandbox/start-*.sh deploy/sandbox/sync-web.sh /tmp/ 2>/dev/null; chmod +x /tmp/*.sh
cp deploy/sandbox/*.sh /tmp/; chmod +x /tmp/*.sh
# browser system libraries for Playwright (chromium, firefox, webkit)
[ -d /tmp/wfe/node_modules ] && (cd /tmp/wfe && sudo -E env PATH=$PATH npx playwright install-deps chromium firefox webkit >/dev/null 2>&1 || true)
echo BOOTSTRAP_DONE
