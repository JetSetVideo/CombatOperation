#!/bin/sh
# Usage: tools-free metrics digest for DESTRUCTION runs: summarise.sh <run dir>
python3 - "$1" <<'EOF'
import json, sys
d = sys.argv[1]
keys = ["cells_destroyed","cells_collapsed","debris_live","burning_cells","powered_lights","explosions","destruction_pieces","destruction_us","player_shots","penetrations","impacts_plywood","impacts_wood","impacts_dirt","impacts_sheetmetal","impacts_rubber","impacts_concrete","impacts_steel"]
for line in open(d + "/metrics.jsonl"):
    m = json.loads(line)
    c = m["counters"]
    w = m["window"]
    print(f'{m["png"]:16} t={m["t"]:5.1f} p50={w["ms_p50"]:5.2f} ' + " ".join(f'{k.replace("impacts_","i_")}={c[k]:g}' for k in keys if k in c) + f' | {m.get("label","")}')
try:
    s = json.load(open(d + "/summary.json"))
    print("summary:", {k: s[k] for k in s if k not in ("counters",)})
except Exception as e:
    print("no summary", e)
EOF
