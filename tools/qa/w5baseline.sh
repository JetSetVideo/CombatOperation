#!/bin/bash
# VERIFY3 wave 5 — baseline captures on the frozen HEAD-0468878 build (~/.hermes/cache/scratch/v5base).
#   bash tools/qa/w5baseline.sh [tours|menu|missions|all]
# tours: tour (14 s) on missions 0 1 4 5 7 8 10 11 12, HUD + --no-hud  -> ~/.hermes/cache/scratch/verify3/base/tour_m<N>[_nh]
# menu : CO_MENU_SHOT (empty progress dir) + CO_FLOW_TEST round trip mission 1
# missions: mission_<id>_run 1 4 5 7 8 (w5mission.py --base)
set -u
cd "$(dirname "$0")/../.."
R=$PWD
B=$HOME/.hermes/cache/scratch/v5base
S=$HOME/.hermes/cache/scratch/verify3/base
A=$R/artifacts/qa-wave5/VERIFY3/base
mkdir -p "$S" "$A"
what=${1:-all}
if [ "$what" = tours ] || [ "$what" = all ]; then
  for m in 0 1 4 5 7 8 10 11 12; do
    python3 tools/qa/w5run.py --base --scen tour --mission $m --tag base/tour_m$m
    python3 tools/qa/w5run.py --base --scen tour --mission $m --tag base/tour_m${m}_nh --extra="--no-hud"
  done
fi
if [ "$what" = menu ] || [ "$what" = all ]; then
  rm -rf "$S/menu"; mkdir -p "$S/menu/prog"
  ( cd "$B" && CO_PROGRESS_DIR=$S/menu/prog CO_MENU_SHOT=$S/menu/menu_empty.png ./target/debug/combat_operation --width 960 --height 540 > "$S/menu/menu.log" 2>&1 )
  echo "menu rc=$? $(ls -la $S/menu/menu_empty.png 2>&1)"
  D=$S/flow; rm -rf "$D"; mkdir -p "$D"
  ( cd "$B" && CO_FLOW_TEST=$D CO_PROGRESS_DIR=$D/prog ./target/debug/combat_operation --width 960 --height 540 > "$D/run.log" 2>&1 & )
  for i in $(seq 1 60); do [ -f "$D/flow_done.json" ] && break; sleep 2; done
  echo "flow done after ~$((i*2)) s: $(ls $D)"
fi
if [ "$what" = missions ] || [ "$what" = all ]; then
  python3 tools/qa/w5mission.py base 1 4 5 7 8 --base --max-siblings 99
fi
