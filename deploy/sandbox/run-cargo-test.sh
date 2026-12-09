#!/bin/bash
export PATH=$HOME/.cargo/bin:$PATH CARGO_TARGET_DIR=/workspace/cache/wt CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 MAILPIT_API=http://127.0.0.1:8025 NO_PROXY=localhost,127.0.0.1
cd /workspace/work/wigmore-doc/backend
cargo test -j1 --no-run > /tmp/cargo-build-tests.log 2>&1
cargo test -j1 --no-fail-fast "$@" -- --test-threads=4 > /tmp/cargo-full.log 2>&1
echo "EXIT $?" >> /tmp/cargo-full.log
