#!/usr/bin/env python3
"""CAMPAIGN: condensed trace (changes of gait/awareness/hp/objectives, plus stalls). usage: tracesum.py <trace.jsonl> [from_run]"""
import json, math, sys
rows = [json.loads(l) for l in open(sys.argv[1])]
t0 = float(sys.argv[2]) if len(sys.argv) > 2 else -1
prev = None; still = 0.0
for a, b in zip(rows, rows[1:]):
    if a['run'] < t0: continue
    moved = math.dist(a['pos'], b['pos'])
    still = still + (b['run'] - a['run']) if moved < 0.02 and a['phase'] == 1 else 0.0
    key = (a['gait'], round(a['aw'], 1), a['combat'], a['alarm'], int(a['hp'] // 20), tuple(a['done']), a['phase'], still > 3.0)
    if key != prev:
        print(f"{a['run']:7.1f} pos=({a['pos'][0]:6.2f},{a['pos'][1]:5.2f},{a['pos'][2]:7.2f}) {a['gait']:13s} aw={a['aw']:.2f} combat={a['combat']} alarm={int(a['alarm'])} hp={a['hp']:5.1f} done={a['done']} ph={a['phase']}{' STILL %.1fs' % still if still > 3 else ''}")
        prev = key
