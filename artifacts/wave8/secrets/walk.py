"""Where he was at each picture: python3 artifacts/wave8/secrets/walk.py <look|take> <level>"""
import json
import os
import sys

p = os.path.expanduser(f"~/.hermes/cache/scratch/w8/secrets/{sys.argv[1]}_m{sys.argv[2]}/metrics.jsonl")
for x in open(p):
    j = json.loads(x)
    c = j["counters"]
    pos = j.get("pos") or j.get("player", {}).get("pos")
    print(f"{j['t']:5.1f} {j.get('label'):16} {[round(v, 2) for v in pos]} yaw {c.get('camera_yaw_deg', 0):6.1f} tag {c.get('ctx_tag', 0):g} found {c.get('secret8_found', 0):g}")
