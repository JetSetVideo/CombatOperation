#!/usr/bin/env python3
"""VERIFY3 wave 5 — jury inputs for the wave-5 FEATURES (complements tools/jury/reel.py, which covers the levels).

  python3 tools/qa/w5reel.py --round V5 [--only kick,range,...] [--size jury|small]

One game instance at a time (waits for siblings to exit, max 10 min, then runs anyway and flags contention).
Runs land in ~/.hermes/cache/scratch/verify3/reel/<name>/ (outside iCloud); the selected frames are copied to
docs/jury/<round>/inputs/wave5/<name>_<nn>.png and listed in docs/jury/<round>/inputs/wave5/INDEX.md with the
frame's OWN telemetry (picked by a counter condition, never by time). Menu pages use CORE/FRONT's menu hooks.
"""
import argparse
import json
import os
import shutil
import subprocess
import time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BIN = os.path.join(ROOT, "target/debug/combat_operation")
SCR = os.path.expanduser("~/.hermes/cache/scratch/verify3/reel")

# name, scenario, extra args, env, frame picker (counter key, predicate), max frames, telemetry keys for INDEX
FEATURES = [
    ("launcher_preview", "arms_gl_real", [], {"CO_AI_PASSIVE": "1"}, ("arms_gl_preview_armed", lambda v: v >= 1), 2,
     ["arms_gl_preview_range_m", "arms_gl_detonations"]),
    ("launcher_blast", "arms_gl_real", [], {"CO_AI_PASSIVE": "1"}, ("fx_explosions", lambda v: v >= 1), 2, ["arms_fragments", "fx_explosions"]),
    ("heat_glow", "char5_gear", ["--no-hud"], {"CO_AI_PASSIVE": "1", "CO_CHAR5_HEAT": "ramp", "CO_CHAR5_MAG_TEST": "1.2"},
     ("gear_glow_heat", lambda v: v >= 0.7), 2, ["gear_glow_heat", "gear_mags_ground"]),
    ("heat_overheat_m10", "qa_v5_heat", ["--mission", "10"], {"CO_AI_PASSIVE": "1"}, ("arms_heat_lockouts", lambda v: v >= 1), 2,
     ["arms_heat_c", "arms_heat01", "fx_barrel_wisps"]),
    ("reload_kick", "motion6_kick", [], {"CO_AI_PASSIVE": "1", "CO_PROPS_TESTBED": "1", "CO_MOTION6_TEST_KICK": "4,1.5"},
     ("motion6.kick_contacts", lambda v: v >= 1), 2, ["motion6.kick_contacts", "props_kicks"]),
    ("reloads", "motion6_reloads", [], {"CO_AI_PASSIVE": "1"}, ("motion6.mag_drops", lambda v: v >= 1), 3, ["motion6.reload_class", "motion6.mag_drops"]),
    ("props_chain", "qa_props_chain", [], {"CO_AI_PASSIVE": "1", "CO_PROPS_TESTBED": "1", "CO_PROPS_TEST_KICK": "2.5"},
     ("props_explosions", lambda v: v >= 2), 3, ["props_explosions", "props_shards_settled", "props_ignites"]),
    ("glass", "qa_props_chain", [], {"CO_AI_PASSIVE": "1", "CO_PROPS_TESTBED": "1"}, ("props_glass_shatters", lambda v: v >= 1), 2,
     ["props_shards_settled", "props_crunches"]),
    ("impact_frame", "fx6_hooks", ["--mission", "9"], {"CO_AI_PASSIVE": "1", "CO_FX6_TEST": "explosion@4,kick@5.5,headshot@8", "CO_FX6_HOLD": "8"},
     ("fx_impact_on", lambda v: v >= 1), 3, ["fx_impact_frames", "fx_hitstop_ms"]),
    ("entrance_cutin", "tactics4_entr_m8", ["--duration", "10"], {"CO_AI_PASSIVE": "1", "CO_TACTICS4_TEST_ENTRANCE": "all@0.3"},
     ("fx_cutins", lambda v: v >= 1), 2, ["fx_cutins", "fx_entrances"]),
    ("shoulder_swap", "qa_camera5_walls", [], {"CO_AI_PASSIVE": "1"}, ("camera_shoulder", lambda v: v < 0), 2,
     ["camera_shoulder_current", "camera_shoulder_reason", "camera_inside_solid"]),
    ("goliath", "qa_v5_robot", [], {"CO_AI_PASSIVE": "1", "CO_CHAR5_ROBOT": "1", "CO_CHAR5_ROBOT_AT": "1.5,12"},
     ("robot_health01", lambda v: v < 0.95), 3, ["robot_health01", "robot_plates_left", "robot_limbs_left"]),
    ("lair_m11", "sets5_m11", [], {"CO_AI_PASSIVE": "1"}, ("robot_n", lambda v: True), 3, ["robot_n", "bots_alive"]),
    ("range", "sets5_range", [], {"CO_AI_PASSIVE": "1", "CO_SETS5_RANGE_TEST": "1"}, ("range_hits", lambda v: v >= 1), 3,
     ["range_score", "range_hits", "range_table_guns"]),
]
MENU = [("menu_title", "title"), ("menu_campaign", "campaign:4"), ("codex_agent", "codex:agent_m11"),
        ("codex_launcher", "codex:weapon_gl40"), ("codex_goliath", "codex:robot_goliath"), ("codex_faction", "codex:faction_m7")]


def sibs():
    r = subprocess.run(["pgrep", "-x", "combat_operation"], capture_output=True, text=True)
    return len(r.stdout.split())


def wait_idle():
    t0 = time.time()
    while sibs() and time.time() - t0 < 600:
        time.sleep(10)
    return sibs()


def flat(r):
    c = dict(r.get("counters") or {})
    return c


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--round", default="V5")
    ap.add_argument("--only", default="")
    ap.add_argument("--size", default="jury")
    a = ap.parse_args()
    only = set(x for x in a.only.split(",") if x)
    out = os.path.join(ROOT, "docs/jury", a.round, "inputs", "wave5")
    os.makedirs(out, exist_ok=True)
    size = [] if a.size == "jury" else ["--width", "960", "--height", "540"]
    idx = [f"# {a.round} wave-5 feature inputs (VERIFY3, tools/qa/w5reel.py, {time.strftime('%Y-%m-%d %H:%M')})", "",
           f"Binary {time.strftime('%H:%M:%S', time.localtime(os.path.getmtime(BIN)))}. Frames picked by the frame's own counters.", ""]
    prog = os.path.join(SCR, "prog")
    os.makedirs(prog, exist_ok=True)
    sys_seed = os.path.join(ROOT, "tools/qa")
    import sys
    sys.path.insert(0, sys_seed)
    from w5menu import SEED
    json.dump(SEED, open(os.path.join(prog, "progress.json"), "w"))
    for name, page in MENU:
        if only and name not in only:
            continue
        s = wait_idle()
        png = os.path.join(out, f"{name}.png")
        e = dict(os.environ, CO_MENU_DRYRUN="1", CO_PROGRESS_DIR=prog, CO_MENU_PAGE=page, CO_MENU_SHOT=png)
        p = subprocess.run([BIN] + size, env=e, capture_output=True, text=True, cwd=ROOT)
        idx.append(f"- `{name}.png` menu page `{page}` (seeded progress: M2 attempted, M3 completed, M4 all objectives) rc {p.returncode} siblings {s}")
        print(name, p.returncode, flush=True)
    for name, scen, extra, env, (key, pred), nmax, keys in FEATURES:
        if only and name not in only:
            continue
        s = wait_idle()
        d = os.path.join(SCR, name)
        shutil.rmtree(d, ignore_errors=True)
        os.makedirs(d)
        e = dict(os.environ, **env)
        p = subprocess.run([BIN, "--scenario", scen, "--shots", d] + size + extra, env=e, capture_output=True, text=True, cwd=ROOT)
        rows = []
        mp = os.path.join(d, "metrics.jsonl")
        if os.path.exists(mp):
            for l in open(mp):
                try:
                    rows.append(json.loads(l))
                except ValueError:
                    pass
        hits = [r for r in rows if key in flat(r) and pred(flat(r)[key]) and r.get("png")]
        # spread the picks over the matching frames
        pick = hits if len(hits) <= nmax else [hits[int(i * (len(hits) - 1) / (nmax - 1))] for i in range(nmax)] if nmax > 1 else hits[:1]
        idx.append(f"## {name} — scenario `{scen}` {' '.join(extra)} env {env} rc {p.returncode} siblings {s} ({len(hits)} matching frames)")
        for i, r in enumerate(pick):
            src = r["png"] if os.path.isabs(r["png"]) else os.path.join(d, os.path.basename(r["png"]))
            dst = os.path.join(out, f"{name}_{i + 1:02d}.png")
            if os.path.exists(src):
                shutil.copy(src, dst)
            c = flat(r)
            nums = ", ".join(f"{k} {c[k]:.3g}" for k in keys if isinstance(c.get(k), (int, float)))
            idx.append(f"- `{os.path.basename(dst)}` t={r.get('t', 0):.1f}s label '{r.get('label', '')}' — {nums}")
        if not pick:
            idx.append(f"- NO FRAME matched `{key}` (see {d})")
        idx.append("")
        print(name, p.returncode, len(hits), flush=True)
    open(os.path.join(out, "INDEX.md"), "a" if only else "w").write("\n".join(idx) + "\n")
    print("wrote", out)


if __name__ == "__main__":
    main()
