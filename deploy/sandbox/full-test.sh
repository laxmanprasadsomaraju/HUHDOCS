#!/bin/bash
# usage: full-test.sh <logname> [cargo test args]
export PATH=$HOME/.cargo/bin:$PATH CARGO_TARGET_DIR=/tmp/wt CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 MAILPIT_API=http://127.0.0.1:8025 NO_PROXY=localhost,127.0.0.1 no_proxy=localhost,127.0.0.1 GOTENBERG_URL=http://localhost:3001
command -v mold >/dev/null && export RUSTFLAGS="-C link-arg=-fuse-ld=mold"
cd /workspace/work/wigmore-doc/backend
log=/tmp/$1.log; shift
cargo test -j1 --no-fail-fast "$@" -- --test-threads=4 > $log 2>&1; echo "EXIT $?" >> $log
