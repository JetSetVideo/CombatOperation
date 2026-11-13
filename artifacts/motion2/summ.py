#!/usr/bin/env python3
"""Compact per-shot summary of a harness metrics.jsonl for MOTION2 runs.
usage: summ.py <metrics.jsonl> [counter-prefix ...]"""
import json, sys

path = sys.argv[1]
prefixes = sys.argv[2:] or ["footsteps_player", "motion2.last_step", "landings_player", "motion2.grip", "motion2.hold", "motion2.limp", "gear_foregrip", "motion.rag", "motion.mode"]
for line in open(path):
    m = json.loads(line)
    c = m.get("counters", {})
    p = m.get("player", {})
    sel = {k.replace("footsteps_player.", "fp."): round(v, 3) for k, v in c.items() if any(k.startswith(x) for x in prefixes)}
    pos = [round(x, 2) for x in p.get("pos", [])]
    print(f"{m.get('png')} t={m.get('t', 0):.1f} [{m.get('label')}] pos={pos} hp={round(p.get('hp', -1))} gait={p.get('gait')} w={p.get('weapon')} {sel}")
