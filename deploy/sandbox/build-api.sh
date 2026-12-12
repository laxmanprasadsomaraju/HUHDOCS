#!/bin/bash
bash /workspace/work/wigmore-doc/deploy/sandbox/ct.sh build build -j2
cp /tmp/build.log /tmp/build.log 2>/dev/null; tail -1 /tmp/build.log
