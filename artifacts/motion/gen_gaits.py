#!/usr/bin/env python3
"""Generate crates/co_game/scenarios/motion_gaits.json: movement segments + a side camera
keyed at each shot time, placed from a probe run's metrics (player x/z by time).
Usage: python3 artifacts/motion/gen_gaits.py <probe metrics.jsonl>"""
import json, sys, bisect

segs = [
    (0.0, {}, "idle"),
    (2.5, {"move": [0, 1], "sneak": True}, "sneak"),
    (5.0, {"move": [0, 0.55]}, "walk"),
    (7.0, {"move": [0, 1]}, "run"),
    (8.5, {"move": [0, 1], "sprint": True}, "sprint"),
    (9.7, {}, "stop"),
    (10.5, {"move": [0, 0.6], "crouch": True}, "crouch walk"),
    (12.5, {}, "crouch idle"),
    (12.7, {"crouch": True}, "stand up"),
    (13.2, {"move": [0, 1], "jump": True}, "run jump takeoff"),
    (13.5, {"move": [0, 1]}, "airborne"),
    (14.1, {"move": [0, 1]}, "landing"),
    (14.6, {"move": [-1, 0]}, "strafe left"),
    (15.5, {"move": [0, -0.6]}, "walk backward"),
    (16.5, {"lean": 1.0}, "idle lean right"),
]
shots = [2.0, 4.0, 6.2, 8.0, 9.3, 11.5, 13.24, 13.6, 14.16, 14.26, 15.2, 16.2, 17.2]

pts = []
for line in open(sys.argv[1]):
    d = json.loads(line)
    pts.append((d["t"], d["player"]["pos"]))
pts.sort()
ts = [p[0] for p in pts]

def pos_at(t):
    i = bisect.bisect_left(ts, t)
    if i <= 0:
        return pts[0][1]
    if i >= len(pts):
        return pts[-1][1]
    (t0, a), (t1, b) = pts[i - 1], pts[i]
    u = (t - t0) / (t1 - t0)
    return [a[k] + (b[k] - a[k]) * u for k in range(3)]

def seg_at(t):
    cur = segs[0]
    for s in segs:
        if s[0] <= t:
            cur = s
    return cur

keys = []
events = sorted([(s[0], "seg", s) for s in segs] + [(t - 0.12, "cam", t) for t in shots])
for t, kind, payload in events:
    base_t, fields, label = seg_at(t + 1e-6) if kind == "cam" else payload
    k = {"t": round(t, 3)}
    k.update(fields)
    k["label"] = label
    st = t + 0.12 if kind == "cam" else t
    p = pos_at(st if kind == "cam" else t + 0.3)
    # Side view from the player's right (+X), 4 m away, low, looking at the shins/hips.
    k["cam"] = {"pos": [round(p[0] + 4.0, 2), 0.95, round(p[2] + 0.4, 2)], "look_at": [round(p[0], 2), 0.7, round(p[2], 2)], "fov": 45}
    keys.append(k)

scen = {"duration": 18.3, "shot_every": float(sys.argv[2]) if len(sys.argv) > 2 else 100, "shots_at": shots, "keys": keys}
out = "crates/co_game/scenarios/motion_gaits.json"
json.dump(scen, open(out, "w"), indent=1)
print(f"wrote {out}: {len(keys)} keys, {len(shots)} shots")
