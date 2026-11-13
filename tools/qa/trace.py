#!/usr/bin/env python3
"""Per-run gameplay trace (Tester A): one row per screenshot with the fields that matter for probes.

Usage: python3 tools/qa/trace.py <shots_dir> [fields...]
Default fields: label, pos, hp, regen_cap, stance, gait, grounded, speed, weapon, switching, spread_deg,
plus counters that CHANGED since the previous shot (cumulative deltas), filtered to gameplay keys.
"""
import json
import os
import sys

KEEP = ("hit_", "body_hits", "kills", "penetrations", "player_", "switch", "regen", "ai_bot", "ai_max_awareness",
        "ai_states_", "injury_", "limp", "landing", "motion.stance", "motion.mode", "impacts_water", "mission_")


def main():
    d = sys.argv[1]
    prev = {}
    for line in open(os.path.join(d, "metrics.jsonl")):
        try:
            m = json.loads(line)
        except ValueError:
            continue
        p = m.get("player") or {}
        c = m.get("counters") or {}
        delta = {k: round(v - prev.get(k, 0), 2) for k, v in c.items()
                 if k.startswith(KEEP) and isinstance(v, (int, float)) and abs(v - prev.get(k, 0)) > 1e-3
                 and not k.endswith(("_x", "_yaw", "_light"))}
        prev = c
        print("%s t=%5.1f %-28s pos=%s hp=%3.0f cap=%3.0f %s/%s gr=%s v=%.1f %s sw=%.2f spr=%.1f d=%s" % (
            m.get("png"), m.get("t", 0), (m.get("label") or "")[:28], [round(x, 1) for x in p.get("pos", [])],
            p.get("hp", -1), p.get("regen_cap", -1), p.get("stance"), p.get("gait"), int(bool(p.get("grounded"))),
            p.get("speed", 0), (p.get("weapon") or "")[:16], p.get("switching", 0), p.get("spread_deg", 0),
            json.dumps(delta, separators=(",", ":"))[:400]))


if __name__ == "__main__":
    main()
