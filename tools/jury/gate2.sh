#!/bin/bash
# Gate after wave 2: everything serialised, idle machine, kept awake.
# 1) full tests  2) missions 1,4,5,7,8 to the debrief  3) ink-pass cost  4) jury V2 reel
cd "$(dirname "$0")/../.." || exit 1
LOG=artifacts/gate2
mkdir -p $LOG
echo "== tests $(date +%T)"
NO_COLOR=1 cargo test --workspace 2>&1 | grep -E "test result|FAILED|panicked" | awk '/test result/{p+=$4;f+=$6} /FAILED|panicked/{print} END{print "TESTS passed",p,"failed",f}'
BIN=$LOG/co_gate2
cp target/debug/combat_operation $BIN
for m in 1 4 5 7 8; do
  out=artifacts/shots/gate2/m$m; rm -rf $out; mkdir -p $out
  CO_CAMPAIGN_END=$out CO_CAMPAIGN_TRACE=$out/trace.jsonl $BIN --scenario mission_${m}_run --shots $out --width 960 --height 540 > $out/run.log 2>&1
  printf "m%s exit %s: " $m $?
  python3 -c "import json,sys
try:
  d=json.load(open('$out/debrief.json')); print({k:d.get(k) for k in ['completed','time_s','total','grade','alarm','dead']})
except Exception as e: print('NO DEBRIEF', e)"
done
echo "== ink pass cost (tour, CO_RENDER_POST_REPEAT 1 vs 11) $(date +%T)"
for rep in 1 11 1 11; do
  CO_RENDER_POST_REPEAT=$rep $BIN --scenario tour --duration 8 2>&1 | grep SUMMARY | grep -oE '"ms_p50":[0-9.]+' | sed "s/^/rep=$rep /"
done
echo "== reel V2 $(date +%T)"
python3 tools/jury/reel.py --round V2 > $LOG/reel.log 2>&1
tail -25 $LOG/reel.log
echo "== done $(date +%T)"
