#!/bin/bash
# Row switch and whole missions: bash artifacts/wave8/secrets/control.sh off | mission <id> <seconds> [E2]
# `off` runs M1's take scenario with CO_W8_OFF=E2: nothing may be there. `mission` runs mission_<id>_run, with E2 = row off.
cd "$(dirname "$0")/../../.." || exit 1
W="$HOME/.hermes/cache/scratch/w8"; LOCK="$W/gpu.lock"; OUT="$W/secrets"
got=
for _ in $(seq 170); do
  mkdir "$LOCK" 2>/dev/null && { got=1; break; }
  sleep 3
done
[ -n "$got" ] || { echo "lock busy, nothing was run"; exit 1; }
trap 'rmdir "$LOCK" 2>/dev/null' EXIT
if [ "$1" = off ]; then
  d="$OUT/take_moff"; rm -rf "$d"
  CO_W8_OFF=E2 CO_AI_PASSIVE=1 CO_LIGHT_SPAWN="$(awk '$1 == 1 { print $2 }' "$W/secret_spawns.txt")" "$OUT/bin/combat_operation" --scenario secret8_take_m1 --shots "$d" --width 960 --height 540 --duration 12 >"$OUT/off.log" 2>&1
else
  d="$OUT/mission_m$2${4:-}"; rm -rf "$d"
  CO_W8_OFF="${4:-none}" "$OUT/bin/combat_operation" --scenario "mission_$2_run" --shots "$d" --width 960 --height 540 --duration "$3" >"$OUT/mission.log" 2>&1
fi
python3 - "$d" <<'P'
import json, sys
c = [json.loads(x) for x in open(sys.argv[1] + "/metrics.jsonl")][-1]["counters"]
print(sys.argv[1].split("/")[-1], {k: round(c.get(k, -1), 2) for k in ("secret8_here", "secret8_open", "mission_obj_done", "mission_score", "mission_alarm", "mission_phase", "ai_path_fail", "world_solids", "nav_us", "ai_us")})
P
rm -rf "$d"
