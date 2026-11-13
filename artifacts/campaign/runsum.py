#!/usr/bin/env python3
"""CAMPAIGN: compact view of a harness run. usage: runsum.py <shots_dir> [--all]
Prints one row per shot: t, label, player pos, hp, gait/stance, mission phase/obj/alarm/score, AI combat/alerted.
"""
import json, os, sys

d = sys.argv[1]
rows = [json.loads(l) for l in open(os.path.join(d, 'metrics.jsonl'))]
for r in rows:
    c = r.get('counters', {})
    p = r.get('player', {})
    pos = p.get('pos') or [0, 0, 0]
    print(f"{r['t']:6.1f} {str(r.get('label'))[:26]:26s} pos=({pos[0]:7.2f},{pos[1]:5.2f},{pos[2]:7.2f}) hp={p.get('hp', 0):5.1f} "
          f"{str(p.get('gait'))[:6]:6s}/{str(p.get('stance'))[:6]:6s} ph={c.get('mission_phase', -1):.0f} obj={c.get('mission_obj_done', 0):.0f}/{c.get('mission_obj_total', 0):.0f} "
          f"alarm={c.get('mission_alarm', 0):.0f} combat={c.get('ai_states_combat', 0):.0f} alerted={c.get('ai_states_alerted', 0):.0f} aw={c.get('ai_max_awareness', 0):.2f} "
          f"score={c.get('mission_score', 0):.0f} grade={chr(int(c.get('mission_grade', 32)))} p50={(r.get('window') or {}).get('ms_p50', 0):.1f} {r.get('png', '')}")
s = os.path.join(d, 'summary.json')
if os.path.exists(s):
    j = json.load(open(s))
    print('SUMMARY', json.dumps(j.get('frame_time')), 'duration', j.get('duration'))
