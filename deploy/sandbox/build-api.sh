#!/bin/bash
export PATH=$HOME/.cargo/bin:$PATH CARGO_TARGET_DIR=/workspace/cache/wt CARGO_PROFILE_DEV_DEBUG=0
cd /workspace/work/wigmore-doc/backend && cargo build -j2 > /tmp/build.log 2>&1; echo "EXIT $?" >> /tmp/build.log
