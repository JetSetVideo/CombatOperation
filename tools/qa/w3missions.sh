#!/bin/bash
# VERIFY wave 3: missions 1/4/5/7/8 to the debrief, ONE instance at a time (gate-2 recipe, scratch output).
# usage: tools/qa/w3missions.sh <tag> [missions...]   -> ~/.hermes/cache/scratch/verify/<tag>/m<N>/debrief.json
# summary line per mission appended to artifacts/qa/w3/missions_<tag>.log
cd "$(dirname "$0")/../.." || exit 1
tag=$1; shift
ms=${*:-"1 4 5 7 8"}
LOG=artifacts/qa/w3/missions_$tag.log
for m in $ms; do
  out=$HOME/.hermes/cache/scratch/verify/$tag/m$m; rm -rf "$out"; mkdir -p "$out"
  while pgrep -x combat_operation >/dev/null && [ "$(pgrep -x combat_operation | wc -l)" -ge 3 ]; do sleep 10; done
  t0=$(date +%s)
  CO_CAMPAIGN_END=$out CO_CAMPAIGN_TRACE=$out/trace.jsonl caffeinate -i ./target/debug/combat_operation \
    --scenario mission_${m}_run --shots "$out" --width 960 --height 540 > "$out/run.log" 2>&1
  rc=$?
  python3 - "$out" "$m" "$rc" "$(( $(date +%s) - t0 ))" "$(stat -f %Sm -t %H:%M:%S target/debug/combat_operation)" <<'EOF' | tee -a "$LOG"
import json, os, sys
out, m, rc, secs, binm = sys.argv[1:]
r = {"mission": int(m), "rc": int(rc), "wall_s": int(secs), "bin": binm}
p = os.path.join(out, "debrief.json")
if os.path.exists(p):
    d = json.load(open(p))
    r.update({k: d.get(k) for k in ("completed", "dead", "aborted", "time_s", "total", "grade", "alarm", "kills", "damage_taken")})
else:
    r["debrief"] = "MISSING"
    s = os.path.join(out, "stuck.json")
    if os.path.exists(s):
        r["stuck"] = json.load(open(s))
log = open(os.path.join(out, "run.log"), errors="replace").read()
r["panic"] = "panicked" in log
print(json.dumps(r))
EOF
done
