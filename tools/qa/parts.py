#!/usr/bin/env python3
"""Body-part attribution from a CO_BAL_DEBUG=1 run log (Tester A).

Usage: python3 tools/qa/parts.py <shots_dir> [--player 1]
Needs <shots_dir>/run.log written by tools/qa/matrix.py with --env CO_BAL_DEBUG=1, and the scenario's
fire keys labelled "fire <part> <dist>" (tools/qa/gen_scenarios.py). The k-th player `[bal] shot` line is
matched to the k-th fire pulse (one round per 0.08 s pulse). For each, prints aimed part vs BodyHit parts
(victim, part, damage), and a mismatch verdict. Region match = same co_core region family by name.
"""
import json
import os
import re
import sys

SHOT = re.compile(r"\[bal\] shot EntityId\((\d+)\) (\w+) first_id (\d+) origin Vec3\(([-\d.e]+), ([-\d.e]+), ([-\d.e]+)\)")
HIT = re.compile(r"\[bal\] #(\d+) BodyHit \{ victim: EntityId\((\d+)\), part: (\w+), pos: Vec3\(([-\d.e]+), ([-\d.e]+), ([-\d.e]+)\).*?damage: ([-\d.e]+)")
FAMILY = {"head": ("Head", "Neck"), "chest": ("Chest", "Heart", "UpperBack", "MiddleBack", "Abdomen", "Shoulder"),
          "leg": ("UpperLeg", "Knee", "LowerLeg", "Ankle", "Foot", "Toes", "Hips", "Buttocks", "Groin"),
          "hand": ("Hand", "Fingers", "LowerArm", "Elbow")}


def analyse(d, player="1"):
    log = open(os.path.join(d, "run.log")).read().splitlines()
    sc = None
    summ = os.path.join(d, "summary.json")
    if os.path.exists(summ):
        name = json.load(open(summ)).get("args", {}).get("scenario")
        p = os.path.join(os.path.dirname(__file__), "..", "..", "crates/co_game/scenarios", "%s.json" % name)
        if name and os.path.exists(p):
            sc = json.load(open(p))
    pulses = [k["label"] for k in (sc or {}).get("keys", []) if k.get("fire") and k.get("label", "").startswith("fire ")]
    proj_owner, player_shots, hits = {}, [], {}
    LBL = re.compile(r'"label":"after (\w+) ')
    after_seen = 0
    for line in log:
        if line.startswith("[harness] {"):
            if LBL.search(line):
                after_seen += 1
            continue
        m = SHOT.search(line)
        if m:
            proj_owner[int(m.group(3))] = m.group(1)
            if m.group(1) == player:
                player_shots.append((int(m.group(3)), m.group(2), tuple(float(x) for x in m.group(4, 5, 6)), after_seen))
            continue
        m = HIT.search(line)
        if m:
            hits.setdefault(int(m.group(1)), []).append((m.group(2), m.group(3), float(m.group(7))))
    rows = []
    # boundaries: cumulative player_shots counter at each "after <part>" screenshot (metrics.jsonl)
    bounds = []
    for line in open(os.path.join(d, "metrics.jsonl")):
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if (m.get("label") or "").startswith("after "):
            bounds.append((m.get("counters") or {}).get("player_shots", 0))
    for i, (pid, cal, origin, _) in enumerate(player_shots):
        # round i+1 belongs to the first pulse whose "after" screenshot already counted it
        pi = next((j for j, b in enumerate(bounds) if b >= i + 1), len(pulses))
        aimed = pulses[pi].split()[1] if pi < len(pulses) else "?"
        got = hits.get(pid, [])
        bot_hits = [h for h in got if h[0] != player]
        ok = any(h[1].startswith(FAMILY.get(aimed, ("?",))) for h in bot_hits)
        rows.append({"k": i + 1, "pulse": pulses[pi] if pi < len(pulses) else "(extra round)", "aimed": aimed, "caliber": cal,
                     "origin": [round(x, 1) for x in origin], "hits": bot_hits,
                     "verdict": "MATCH" if ok else ("MISS" if not bot_hits else "WRONG_PART")})
    taken = [h for hs in hits.values() for h in hs if h[0] == player]
    return {"dir": d, "player_rounds": len(player_shots), "pulses": len(pulses), "rows": rows,
            "player_hits_taken": len(taken), "bot_rounds": sum(1 for o in proj_owner.values() if o != player)}


def main():
    out = []
    for d in sys.argv[1:]:
        if d.startswith("--"):
            continue
        r = analyse(d)
        out.append(r)
        print("== %s rounds=%d pulses=%d bot_rounds=%d player_hits_taken=%d" % (d, r["player_rounds"], r["pulses"], r["bot_rounds"], r["player_hits_taken"]))
        for row in r["rows"]:
            print("  #%d %-18s aimed=%-5s %s %s" % (row["k"], row["pulse"], row["aimed"], row["verdict"],
                  ", ".join("%s@bot%s %.0fdmg" % (h[1], h[0], h[2]) for h in row["hits"])))
    os.makedirs("artifacts/qa", exist_ok=True)
    with open("artifacts/qa/parts.json", "a") as f:
        for r in out:
            f.write(json.dumps(r) + "\n")


if __name__ == "__main__":
    main()
