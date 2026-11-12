#!/bin/bash
# RENDER perf A/B on the tour scenario (interleaved to average out sibling load).
# usage: artifacts/render/perf_ab.sh <rounds>
cd /Users/macmax/Desktop/CombatOperation
R=${1:-2}
for i in $(seq 1 $R); do
  for cfg in "off:CO_RENDER_CEL=0 CO_RENDER_PREPASS=0" "on:" "rep11:CO_RENDER_POST_REPEAT=11"; do
    name=${cfg%%:*}; envs=${cfg#*:}
    out=$(env $envs ./target/debug/combat_operation --scenario tour --shots artifacts/shots/w1-render/perf_${name}_$i --no-hud 2>&1 | grep SUMMARY)
    p50=$(echo "$out" | python3 -c "import sys,json; d=json.loads(sys.stdin.read().split('SUMMARY ')[1]); f=d['frame_time']; print(round(f['ms_p50'],2), round(f['ms_mean'],2))")
    echo "round $i $name p50/mean $p50 load $(uptime | awk -F'averages: ' '{print $2}')"
  done
done
