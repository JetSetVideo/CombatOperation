#!/usr/bin/env python3
"""Build the sealed jury inputs from the CURRENT binary, one game instance at a time.

  python3 tools/jury/reel.py --round V1 [--maps 0-10] [--skip-features]

Writes docs/jury/<round>/inputs/{full,sheets,features}/ + INDEX.md. Frame numbers come from
the harness metrics.jsonl of the same run (never typed by hand).
"""
import argparse, json, os, shutil, subprocess, sys, time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
BIN = os.path.join(ROOT, "target", "debug", "combat_operation")
# Raw run folders live OUTSIDE the iCloud-synced Desktop: writing hundreds of 3200x1800 PNGs into a synced/indexed
# folder inflated frame times 2-3x at gate 2. Only the selected frames are copied into docs/jury/<round>/inputs.
SHOTS = os.path.expanduser("~/.hermes/cache/scratch/co_jury_runs")

# (feature name, scenario, extra args, env, max frames kept)
FEATURES = [
    ("thermal", "render_thermal", [], {}, 2),
    ("flash_night", "render_flash", ["--night"], {"CO_RENDER_TEST_FLASH": "1"}, 3),
    ("night", "render_night", ["--night"], {}, 2),
    # FXHUD3 R1: panels from a REAL headshot (the strip is gated on a Head BodyHit), bots passive.
    ("headshot_panels", "fxhud4_strip", [], {"CO_AI_PASSIVE": "1"}, 3),
    ("hands_weapons", "gear_weapons", [], {}, 4),
    ("grip_front", "motion2_grip", [], {}, 3),
    ("body_lineup", "body_lineup", ["--no-hud"], {"CO_AI_NO_POSTS": "1"}, 2),
    ("settings_screen", "input_settings", [], {"CO_INPUT_TEST": "open_settings,azerty"}, 3),
    ("mission_intro_m1", "camera3_intro", ["--mission", "1"], {"CO_CAMERA_INTRO": "1"}, 3),
    ("mission_intro_m6", "camera3_intro", ["--mission", "6"], {"CO_CAMERA_INTRO": "1"}, 3),
    # One establishing frame per remaining level, so the jury sees each set's landmark (V2: M8 office,
    # M10 rooftops, M4 yacht never appeared in the over-the-shoulder J-frames).
    *[(f"landmark_m{m}", "camera3_intro", ["--mission", str(m)], {"CO_CAMERA_INTRO": "1"}, 1) for m in (0, 2, 3, 4, 5, 7, 8, 9, 10)],
    ("smoke", "fxhud2_smoke", [], {}, 2),
]


def others_running():
    r = subprocess.run(["pgrep", "-x", "combat_operation"], capture_output=True, text=True)
    return [p for p in r.stdout.split() if p]


def run(scenario, out, extra, env):
    if os.path.isdir(out):
        shutil.rmtree(out)
    while others_running():
        print("[reel] waiting for another game instance to exit...", flush=True)
        time.sleep(10)
    e = dict(os.environ)
    e.update(env)
    t0 = time.time()
    p = subprocess.run([BIN, "--scenario", scenario, "--shots", out] + extra, env=e, capture_output=True, text=True)
    print(f"[reel] {scenario} {' '.join(extra)} exit={p.returncode} {time.time()-t0:.0f}s", flush=True)
    lines = []
    mp = os.path.join(out, "metrics.jsonl")
    if os.path.exists(mp):
        for l in open(mp):
            try:
                lines.append(json.loads(l))
            except Exception:
                pass
    summ = {}
    sp = os.path.join(out, "summary.json")
    if os.path.exists(sp):
        summ = json.load(open(sp))
    return lines, summ


def fmt(m):
    p = m.get("player") or {}
    w = m.get("window") or {}
    lv = m.get("level") or {}
    c = m.get("counters") or {}
    bits = [
        f"t={m.get('t', 0):.1f}s",
        f"frame p50 {w.get('ms_p50', 0):.1f} ms / p95 {w.get('ms_p95', 0):.1f} ms" if w else "frame n/a",
        f"{p.get('gait')}/{p.get('stance')}",
        f"weapon {p.get('weapon')}",
        f"spread {p.get('spread_deg') or 0:.2f}°",
        f"hp {p.get('hp') or 0:.0f}",
        f"bots alive {m.get('bots_alive')}",
        f"shots fired {int(c.get('projectiles_fired', 0))}, body hits {int(c.get('body_hits', 0))}",
    ]
    if lv:
        bits.insert(0, f"{lv.get('name')} {lv.get('year')}{' night' if lv.get('night') else ''}")
    return " · ".join(bits)


def sips(src, dst, width):
    subprocess.run(["sips", "-Z", str(width), src, "--out", dst], capture_output=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--round", default="V1")
    ap.add_argument("--maps", default="0-10")
    ap.add_argument("--skip-features", action="store_true")
    a = ap.parse_args()
    base = os.path.join(ROOT, "docs", "jury", a.round, "inputs")
    for d in ("full", "sheets", "features"):
        os.makedirs(os.path.join(base, d), exist_ok=True)
    lo, hi = (int(x) for x in a.maps.split("-"))
    index = ["# INDEX — what each frame shows (labels from the scenario) + measured numbers (harness metrics)\n"]
    index.append("Frames J1..J9 per level: J1 briefing · J2 idle over-shoulder · J3 walk · J4 sprint · J5 crouched sneak · "
                 "J6 aim+return fire · J7 sustained fire · J8 pan · J9 look up.\n")
    for m in range(lo, hi + 1):
        out = os.path.join(SHOTS, f"jury{a.round}", f"m{m}")
        lines, summ = run("jury_reel", out, ["--mission", str(m)], {})
        index.append(f"\n## M{m}  (run summary: {json.dumps((summ or {}).get('frame_time', {}))[:200]})\n")
        smalls = []
        for k, l in enumerate(lines, start=1):
            png = os.path.join(out, l.get("png", ""))
            if not os.path.exists(png):
                index.append(f"- J{k}: MISSING PNG ({l.get('png')})\n")
                continue
            dst = os.path.join(base, "full", f"M{m}_J{k}.png")
            shutil.copy(png, dst)
            sm = os.path.join(out, f"_s{k}.png")
            sips(png, sm, 800)
            smalls.append(sm)
            index.append(f"- M{m}_J{k} — {l.get('label')} — {fmt(l)}\n")
        if smalls:
            subprocess.run([sys.executable, os.path.join(ROOT, "tools", "qa", "sheet.py"), os.path.join(base, "sheets", f"M{m}.png"),
                            *smalls, "--cols", "3", "--width", "800", "--title", f"M{m}"], capture_output=True)
    if not a.skip_features:
        index.append("\n## Features\n")
        for name, scen, extra, env, keep in FEATURES:
            out = os.path.join(SHOTS, f"jury{a.round}", f"f_{name}")
            tries = 4 if name == "headshot_panels" else 1
            for attempt in range(tries):
                lines, _ = run(scen, out, extra, env)
                # Skip frames taken while the briefing is still up (it auto-closes ~2 s in): jury V1 got
                # identical "thermal_1" / "night_1" dossier frames because of it.
                have = [l for l in lines if os.path.exists(os.path.join(out, l.get("png", ""))) and l.get("t", 0) >= 2.5
                        and not ((l.get("player") or {}).get("switching") or 0) > 0]  # V2: hands_weapons_3 caught "DRAWING..."
                if name == "headshot_panels":  # FXHUD4 R1 (G3): only frames with the full XIII strip on screen
                    strip = [l for l in have if ((l.get("counters") or {}).get("hud_strip_cells") or 0) >= 3
                             and ((l.get("counters") or {}).get("hud_strip_shown") or 0) >= 1]
                    if strip:
                        have = strip
                        break
                    print(f"[reel] {name}: no headshot strip in attempt {attempt + 1}", flush=True)
            if not have:
                index.append(f"- {name}: NO FRAMES\n")
                continue
            if name.startswith("mission_intro") or name.startswith("landmark_m"):
                # CAMERA3 R1 (G7): one frame per intro shot (middle frame of each camera_intro value 1/2/3).
                by = {}
                for l in have:
                    k = int((l.get("counters") or {}).get("camera_intro", 0) or 0)
                    if k > 0:
                        by.setdefault(k, []).append(l)
                picked = [v[len(v) // 2] for _, v in sorted(by.items())][:keep] or have[:keep]
            else:
                step = max(1, len(have) // keep)
                picked = have[::step][:keep]
            for i, l in enumerate(picked, start=1):
                dst = os.path.join(base, "features", f"{name}_{i}.png")
                shutil.copy(os.path.join(out, l["png"]), dst)
                index.append(f"- features/{name}_{i}.png — {l.get('label')} — {fmt(l)}\n")
    with open(os.path.join(base, "INDEX.md"), "w") as f:
        f.writelines(index)
    print("[reel] wrote", base)


if __name__ == "__main__":
    main()
