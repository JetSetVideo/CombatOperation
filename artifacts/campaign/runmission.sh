#!/bin/bash
# CAMPAIGN: run one mission scenario through the harness with a trace.
# usage: artifacts/campaign/runmission.sh <scenario> <tag> [extra harness args...]
# -> artifacts/shots/w1b-campaign/<tag>/ (shots, metrics.jsonl, summary.json, trace.jsonl, run.log)
cd "$(dirname "$0")/../.." || exit 1
sc=$1; tag=$2; shift 2
out=artifacts/shots/w1b-campaign/$tag
mkdir -p "$out"
CO_CAMPAIGN_END=$out CO_CAMPAIGN_TRACE=$out/trace.jsonl ./target/debug/combat_operation --scenario "$sc" --shots "$out" "$@" > "$out/run.log" 2>&1
echo "exit $? $sc -> $out"
python3 artifacts/campaign/runsum.py "$out" | tail -4
