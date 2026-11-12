#!/usr/bin/env python3
"""Feet close-up regions for motion screenshots: project the player's root (metrics pos) through
the scenario camera (pos, look_at, vertical fov; 3200x1800) and print a crop box around the feet.
Usage: python3 artifacts/motion/feet_region.py <scenario.json> <metrics.jsonl> [half_w_m=0.8] [up_m=0.7]"""
import json, math, sys

W, H = 3200, 1800

def norm(v):
    l = math.sqrt(sum(c * c for c in v))
    return [c / l for c in v]

def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]

def dot(a, b):
    return sum(x * y for x, y in zip(a, b))

def project(cam, p):
    f = norm([cam["look_at"][i] - cam["pos"][i] for i in range(3)])
    r = norm(cross(f, [0, 1, 0]))
    u = cross(r, f)
    d = [p[i] - cam["pos"][i] for i in range(3)]
    z = dot(d, f)
    t = math.tan(math.radians(cam.get("fov", 60)) / 2)
    x_ndc = dot(d, r) / (z * t * W / H)
    y_ndc = dot(d, u) / (z * t)
    return (W / 2 * (1 + x_ndc), H / 2 * (1 - y_ndc))

scen = json.load(open(sys.argv[1]))
hw = float(sys.argv[3]) if len(sys.argv) > 3 else 0.8
up = float(sys.argv[4]) if len(sys.argv) > 4 else 0.7
keys = scen["keys"]
for line in open(sys.argv[2]):
    m = json.loads(line)
    t = m["t"]
    cam = None
    for k in keys:
        if k["t"] <= t and "cam" in k:
            cam = k["cam"]
        elif k["t"] <= t:
            cam = None
    if cam is None:
        continue
    p = m["player"]["pos"]
    # Horizontal extent along the camera's right axis, vertical from ground to `up`.
    f = norm([cam["look_at"][i] - cam["pos"][i] for i in range(3)])
    r = norm(cross(f, [0, 1, 0]))
    pts = [project(cam, [p[0] + r[0] * s * hw, p[1] + y, p[2] + r[2] * s * hw]) for s in (-1, 1) for y in (-0.08, up)]
    xs = [int(q[0]) for q in pts]
    ys = [int(q[1]) for q in pts]
    box = [max(0, min(xs)), max(0, min(ys)), min(W, max(xs)), min(H, max(ys))]
    print(f"{t:6.2f} {m.get('label','')!r:22} region={box}")
