#!/bin/bash
# VERIFY3 wave 5 — shared-build watchdog: one `cargo build -p co_game` on the shared target; on failure print the
# error lines with file paths (owner lookup is by path, see docs/wave5/BRIEF.md table) and append to artifacts/qa/w5/builds.log.
#   bash tools/qa/w5build.sh
cd "$(dirname "$0")/../.."
L=$HOME/.hermes/cache/scratch/verify3/build_last.log
mkdir -p artifacts/qa/w5 "$(dirname "$L")"
cargo build -p co_game > "$L" 2>&1
rc=$?
errs=$(grep -E "^error" -A3 "$L" | grep -E "^error|-->" | cut -c1-200 | head -20)
echo "$(date +%H:%M:%S) rc=$rc $(echo "$errs" | grep -- '-->' | sed 's/.*--> //' | cut -d: -f1 | sort -u | tr '\n' ' ')" >> artifacts/qa/w5/builds.log
echo "rc=$rc"
[ $rc -ne 0 ] && echo "$errs"
exit $rc
