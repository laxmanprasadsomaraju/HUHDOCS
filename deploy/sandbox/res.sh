#!/bin/bash
# summarise a cargo test log without printing raw rustc output
grep -E "^test result|FAILED|panicked|error(\[E[0-9]+\])?:|^EXIT" "$1" | grep -v "^warning" | cut -c1-300 | head -${2:-40}
