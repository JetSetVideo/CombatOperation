#!/bin/bash
# VERIFY3 wave 5 — FRONT (A1/A2/A4) independent captures on the current shared build.
#   bash tools/qa/w5front.sh <tag>
# - codex pages weapon_gl40, robot_goliath, agent_m11, faction_m7: two shots at frame 240 and 330 (auto-spin starts after 1.5 s idle, 0.7 rad/s) via FRONT's
#   CO_MENU_SCRIPT runner with MY script (wait/shot/quit only) -> preview turn = pixel delta (tools/qa/w5px.py delta)
# - campaign page with my seeded progress (w5menu.py SEED) -> card colours
# - title page shot; CO_FRONT_OFF=1 title + codex
set -u
cd "$(dirname "$0")/../.."
T=${1:-front}
S=$HOME/.hermes/cache/scratch/verify3/$T
A=$PWD/artifacts/qa-wave5/VERIFY3/$T
rm -rf "$S"; mkdir -p "$S" "$A"
BIN=$PWD/target/debug/combat_operation
printf 'wait:240; shot:a.png\nwait:90; shot:b.png\nquit\n' > "$S/turn.txt"
python3 - "$S" <<'EOF'
import json, sys, os
sys.path.insert(0, "tools/qa")
from w5menu import SEED
os.makedirs(sys.argv[1] + "/prog", exist_ok=True)
json.dump(SEED, open(sys.argv[1] + "/prog/progress.json", "w"))
EOF
for pg in codex:weapon_gl40 codex:robot_goliath codex:agent_m11 codex:faction_m7; do
  n=${pg#codex:}; mkdir -p "$S/$n"
  CO_MENU_DRYRUN=1 CO_PROGRESS_DIR=$S/prog CO_MENU_PAGE=$pg CO_MENU_SHOT_DIR=$S/$n CO_MENU_SCRIPT=$S/turn.txt "$BIN" --width 960 --height 540 > "$S/$n/run.log" 2>&1
  echo "$pg rc=$? pngs=$(ls $S/$n | grep -c png) panic=$(grep -c panicked $S/$n/run.log)"
done
for pg in title campaign:4 campaign:1; do
  n=$(echo $pg | tr ':' '_')
  CO_MENU_DRYRUN=1 CO_PROGRESS_DIR=$S/prog CO_MENU_PAGE=$pg CO_MENU_SHOT=$S/$n.png "$BIN" --width 960 --height 540 > "$S/$n.log" 2>&1
  echo "$pg rc=$? png=$(ls $S/$n.png 2>/dev/null) panic=$(grep -c panicked $S/$n.log)"
done
CO_FRONT_OFF=1 CO_MENU_DRYRUN=1 CO_PROGRESS_DIR=$S/prog CO_MENU_PAGE=codex:agent_m11 CO_MENU_SHOT=$S/off_codex.png "$BIN" --width 960 --height 540 > "$S/off.log" 2>&1
echo "front_off rc=$? panic=$(grep -c panicked $S/off.log)"
cp "$S"/*.png "$A"/ 2>/dev/null
for n in weapon_gl40 robot_goliath agent_m11 faction_m7; do cp "$S/$n/a.png" "$A/${n}_a.png"; cp "$S/$n/b.png" "$A/${n}_b.png"; done 2>/dev/null
ls "$A"
