#!/usr/bin/env python3
"""Gate 6.0: docs/wave6/BASELINE.md from the mission logs of tools/qa/w5mission.py.
usage: w6baseline.py [--after TAG ...]   (before = missions_base1.log; per mission the LAST run of a tag counts)"""
import json, os, sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def runs(tag):
    out = {}
    try:
        for line in open(f"{ROOT}/artifacts/qa/w5/missions_{tag}.log"):
            d = json.loads(line)
            out.setdefault(d["mission"], []).append(d)
    except FileNotFoundError:
        pass
    return out


def cell(d):
    if d is None:
        return "not run"
    if d.get("panic"):
        return "PANIC"
    if "completed" not in d:
        return f"no debrief ({d.get('stopped') or 'stopped'}) at {d.get('final_pos')}"
    end = "completed" if d["completed"] else ("DEAD" if d["dead"] else "not completed")
    return f"{end}, {d['time_s']:.0f} s, {d['grade']}, {'alarm' if d['alarm'] else 'no alarm'}, {d['total']} pts"


tags = sys.argv[2:] if sys.argv[1:2] == ["--after"] else []
base = {m: r[-1] for m, r in runs("base1").items()}
after = {}
for t in tags:
    for m, r in runs(t).items():
        after.setdefault(m, []).extend(r)
print("| Mission | Before (step 1 build) |" + (" After (gate 6.0 build) | Same outcome |" if tags else ""))
print("|---|---|" + ("---|---|" if tags else ""))
for m in range(1, 12):
    b = base.get(m)
    row = f"| M{m} | {cell(b)} |"
    if tags:
        rs = after.get(m, [])
        key = lambda d: d and (d.get("completed"), d.get("grade"), d.get("alarm"))
        same = "-" if not rs or b is None else ("yes" if all(key(a) == key(b) for a in rs) else "NO")
        row += " " + ("<br>".join(cell(a) for a in rs) or "not run") + f" | {same} |"
    print(row)
