#!/bin/bash
# usage: ct.sh <logname> <cargo args...>   (logs to /tmp/<logname>.log, last line "EXIT n")
export PATH=$HOME/.cargo/bin:$PATH CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-/tmp/wt} CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
command -v mold >/dev/null && export RUSTFLAGS="-C link-arg=-fuse-ld=mold"
cd /workspace/work/wigmore-doc/backend
log=/tmp/$1.log; shift
cargo "$@" > $log 2>&1; echo "EXIT $?" >> $log
