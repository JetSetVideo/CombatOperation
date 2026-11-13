#!/usr/bin/env python3
"""Perf matrix: every map x day/night x stress 0/30 (slowest cases) + Proving Ground HUD off (fastest case).

stdlib only. Usage (repo root):
  python3 tools/perf/perf_matrix.py --label m1 [--runs 1] [--maps 0,3,7] [--quick] [--quiet 90] [--build]
Writes artifacts/perf/matrix-<label>/{matrix.json, MATRIX.md} and per-run harness output under <cond>/run_<i>/.
Each condition reuses perf_run.run_once (same sampling: load, other game instances, focus, frontmost app).
"""
import argparse
import json
import os
import statistics
import sys
import types

sys.path.insert(0, os.path.dirname(__file__))
import perf_run as pr  # noqa: E402


def cond_args(base, mission, night, stress, no_hud, scenario):
    return types.SimpleNamespace(
        scenario=scenario, mission=mission, night=night, stress=stress, no_hud=no_hud, duration=base.duration,
        shot_every=0, width=base.width, height=base.height, vsync=base.vsync, timeout=base.timeout, quiet=base.quiet,
        steal_focus=None, hide=None, front=False, bin=base.bin)


def level_name(run_dir):
    try:
        lv = json.load(open(os.path.join(run_dir, "summary.json"))).get("level") or {}
        if lv.get("name"):
            return lv["name"]
    except (OSError, ValueError):
        pass
    p = os.path.join(run_dir, "metrics.jsonl")
    try:
        with open(p) as f:
            line = json.loads(f.readline())
        lv = line.get("level") or {}
        return lv.get("name") or "?"
    except (OSError, ValueError):
        return "?"


def top_us(summary, n=4):
    cu = (summary or {}).get("counters_us") or {}
    items = sorted(((k, v.get("p95", 0)) for k, v in cu.items() if v), key=lambda kv: -kv[1])
    return ", ".join(f"{k} {v:.0f}" for k, v in items[:n])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--label", required=True)
    ap.add_argument("--runs", type=int, default=1)
    ap.add_argument("--maps", default="0,1,2,3,4,5,6,7,8,9,10")
    ap.add_argument("--stress", default="0,30")
    ap.add_argument("--scenario", default="perf_sweep")
    ap.add_argument("--duration", type=float, default=None)
    ap.add_argument("--width", type=int, default=None)
    ap.add_argument("--height", type=int, default=900)
    ap.add_argument("--vsync", action="store_true")
    ap.add_argument("--timeout", type=float, default=240)
    ap.add_argument("--quiet", type=float, default=0)
    ap.add_argument("--bin", default=None)
    ap.add_argument("--no-day", action="store_true")
    ap.add_argument("--no-night", action="store_true")
    ap.add_argument("--build", action="store_true")
    a = ap.parse_args()
    if a.build:
        pr.build()
    out = os.path.join(pr.ROOT, "artifacts", "perf", f"matrix-{a.label}")
    os.makedirs(out, exist_ok=True)
    conds = [("fastest_m0_day_s0_nohud", 0, False, 0, True)]
    for m in [int(x) for x in a.maps.split(",") if x != ""]:
        nights = [n for n in (False, True) if not (n and a.no_night) and not (not n and a.no_day)]
        for night in nights:
            for st in [int(x) for x in a.stress.split(",")]:
                conds.append((f"m{m}_{'night' if night else 'day'}_s{st}", m, night, st, False))
    results = []
    jpath = os.path.join(out, "matrix.json")
    for name, m, night, st, nohud in conds:
        cargs = cond_args(a, m, night, st, nohud, a.scenario)
        runs = []
        for i in range(a.runs):
            rd = os.path.join(out, name, f"run_{i}")
            r = pr.run_once(cargs, rd, {})
            r["level_name"] = level_name(rd)
            runs.append(r)
        rows = [pr.row(r) for r in runs]
        med = {c: (statistics.median([rw[c] for rw in rows if isinstance(rw[c], (int, float))])
                   if any(isinstance(rw[c], (int, float)) for rw in rows) else None) for c in pr.COLS}
        res = {"cond": name, "mission": m, "night": night, "stress": st, "no_hud": nohud,
               "level": runs[0]["level_name"], "median": med, "rows": rows,
               "top_us_p95": top_us(runs[0]["summary"]),
               "shots": sorted(f for f in os.listdir(os.path.join(out, name, "run_0")) if f.endswith(".png"))}
        results.append(res)
        print(f"[matrix] {name} {res['level']}: p50={pr.fmt(med['p50'])} p95={pr.fmt(med['p95'])} "
              f"max={pr.fmt(med['max'])} over16.8={pr.fmt(med['over_16_8'])} main_p95={pr.fmt(med['main_p95_us'])}us "
              f"in2present={pr.fmt(med['in2present_p50_ms'])}ms others={pr.fmt(med['others'])} "
              f"load={pr.fmt(med['load1'])}", flush=True)
        json.dump({"label": a.label, "args": vars(a), "results": results}, open(jpath, "w"), indent=1)
    write_md(out, a, results)


def write_md(out, a, results):
    cols = ["p50", "p95", "p99", "max", "over_16_8", "over_33", "main_p50_us", "main_p95_us", "render_p50_us",
            "acquire_p50_us", "in2present_p50_ms", "in2present_p95_ms", "fire2present_ms", "unfocused", "others", "load1",
            "valid"]
    md = [f"# Perf matrix `{a.label}` — scenario `{a.scenario}`, runs/cond {a.runs}", "",
          "Frame times in ms (harness `Time<Real>` delta, 30 boot frames excluded). `main_*_us` = main schedule "
          "CPU (First→Last); `render_p50_us` = render world extract→cleanup; `acquire` = up to end of ManageViews "
          "(drawable wait); `in2present` = intent sample → present() of the same frame; `others` = other game "
          "instances alive during the run (GPU contention).", "",
          "| cond | level | " + " | ".join(cols) + " | top *_us p95 |", "|---" * (len(cols) + 3) + "|"]
    for r in results:
        md.append(f"| {r['cond']} | {r['level']} | " + " | ".join(pr.fmt(r['median'][c]) for c in cols)
                  + f" | {r['top_us_p95']} |")
    clean = [r for r in results if r["rows"] and all(rw.get("valid") for rw in r["rows"])]
    md += ["", f"Clean conditions (no sibling game instance, GPU < 30 % before start, every run): {len(clean)}/{len(results)}."
               " Frame times of non-clean conditions are NOT perf evidence."]
    valid = [r for r in (clean or results) if isinstance(r["median"].get("p95"), (int, float))]
    if valid:
        worst = max(valid, key=lambda r: r["median"]["p95"])
        best = min(valid, key=lambda r: r["median"]["p50"])
        md += ["", f"Worst p95: **{worst['cond']}** ({worst['level']}) p95 {pr.fmt(worst['median']['p95'])} ms, "
                   f"p99 {pr.fmt(worst['median']['p99'])} ms, max {pr.fmt(worst['median']['max'])} ms.",
               f"Fastest p50: **{best['cond']}** ({best['level']}) p50 {pr.fmt(best['median']['p50'])} ms."]
    open(os.path.join(out, "MATRIX.md"), "w").write("\n".join(md) + "\n")
    print(f"[matrix] wrote {out}/MATRIX.md")


if __name__ == "__main__":
    main()
