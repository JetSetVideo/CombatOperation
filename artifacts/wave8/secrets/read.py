"""What the runs say: python3 artifacts/wave8/secrets/read.py <look|take> <level>...   (last telemetry of each run)"""
import json
import os
import sys

OUT = os.path.expanduser("~/.hermes/cache/scratch/w8/secrets")
KEYS = ["secret8_open", "secret8_found", "secret8_points", "ctx_hand", "ctx_hand_void", "mission_phase", "mission_score", "ai_alarm_raised"]
for m in sys.argv[2:]:
    rows = [json.loads(x) for x in open(f"{OUT}/{sys.argv[1]}_m{m}/metrics.jsonl")]
    c = rows[-1]["counters"]
    print(f"M{m}", " ".join(f"{k}={c.get(k, 0):g}" for k in KEYS))
