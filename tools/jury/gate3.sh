#!/bin/bash
# Gate 3 (after wave 3): serialised, idle machine, no PNGs into the Desktop tree.
# 1) perf: all 11 levels, jury_reel with NO screenshots, 2 passes  2) missions 1,4,5,7,8 (x2 for m1)  3) reel V3
cd "$(dirname "$0")/../.." || exit 1
LOG=artifacts/gate3; mkdir -p $LOG
S=$HOME/.hermes/cache/scratch/gate3; mkdir -p $S
BIN=$S/co_gate3; cp target/debug/combat_operation $BIN
wait_idle() { for i in $(seq 1 60); do l=$(sysctl -n vm.loadavg | awk '{print $2}'); if [ "$(echo "$l < 6" | bc)" = 1 ] && ! pgrep -x combat_operation >/dev/null; then return; fi; sleep 10; done; echo "WARN: machine not idle (load $l)"; }
echo "== perf $(date +%T)"
for pass in 1 2; do
  for m in 0 1 2 3 4 5 6 7 8 9 10; do
    wait_idle
    $BIN --scenario jury_reel --mission $m 2>&1 | grep SUMMARY | python3 -c "
import sys,json
l=sys.stdin.read(); j=json.loads(l[l.index('{'):]); f=j['frame_time']; c=j.get('contention',{})
print('pass$pass M$m p50 %.2f p95 %.2f p99 %.2f max %.1f over16.8 %d/%d over33 %d gpu_start %s load %s'%(f['ms_p50'],f['ms_p95'],f['ms_p99'],f['ms_max'],f['over_16_8ms'],f['frames'],f['over_33ms'],c.get('start',{}).get('gpu_util_pct'),'$(sysctl -n vm.loadavg | awk "{print \$2}")'))" | tee -a $LOG/perf.txt
  done
done
echo "== missions $(date +%T)"
for m in 1 1 4 5 7 8; do
  out=$S/m$m-$RANDOM; mkdir -p $out
  CO_CAMPAIGN_END=$out CO_CAMPAIGN_TRACE=$out/trace.jsonl $BIN --scenario mission_${m}_run --shots $out --width 960 --height 540 > $out/run.log 2>&1
  python3 -c "import json
try:
  d=json.load(open('$out/debrief.json')); print('m$m', {k:d.get(k) for k in ['completed','time_s','total','grade','alarm','dead']})
except Exception as e: print('m$m NO DEBRIEF', '$out')" | tee -a $LOG/missions.txt
done
echo "== reel V3 $(date +%T)"
python3 tools/jury/reel.py --round V3 > $LOG/reel.log 2>&1; tail -30 $LOG/reel.log
echo "== done $(date +%T)"
