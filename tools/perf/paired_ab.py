#!/usr/bin/env python3
"""Paired GPU-cost A/B that survives a contended machine.

When sibling game instances saturate the GPU, absolute frame times are meaningless, but two of OUR instances started
at the same moment on the same scenario see the same contention. The GPU time-slices between processes, so the
variant with less GPU work per frame gets more frames: the ratio B/A of frame-time p50 (or render-world p50)
estimates the relative per-frame cost of the feature that differs. Each pair runs `--reps` times with the launch
order swapped every rep. This is a RELATIVE estimate (fair-share assumption: equal GPU time per process); absolute
ms come from the idle-machine matrix.

stdlib only. Usage:
  python3 tools/perf/paired_ab.py --pairs feat_novol,feat_noprepass,feat_halfres --mission 3 --night --reps 3
Output: artifacts/perf/paired/<label>/pairs.jsonl + report (also `--report`).
"""
import argparse
import json
import os
import statistics
import sys
import threading
import types

sys.path.insert(0, os.path.dirname(__file__))
import pacing_ab as ab  # noqa: E402
import perf_run as pr  # noqa: E402


def ns_for(cond, a):
    env, steal, hide, vsync = ab.CONDS[cond][:4]
    width = ab.CONDS[cond][4] if len(ab.CONDS[cond]) > 4 else None
    return env, types.SimpleNamespace(
        scenario=a.scenario, mission=a.mission, night=a.night, stress=a.stress, no_hud=a.no_hud, duration=a.duration,
        shot_every=0, width=width, height=(width * 9 // 16) if width else 900, vsync=vsync, timeout=180, quiet=0,
        steal_focus=None, hide=None, front=False, bin=a.bin)


def run_pair(base, var, a, out, rep):
    res = {}

    def go(cond, tag):
        env, ns = ns_for(cond, a)
        res[tag] = pr.run_once(ns, os.path.join(out, f"{var}_rep{rep}_{tag}"), env)

    order = [(base, "A"), (var, "B")] if rep % 2 == 0 else [(var, "B"), (base, "A")]
    ths = [threading.Thread(target=go, args=o) for o in order]
    for t in ths:
        t.start()
    for t in ths:
        t.join()
    ra, rb = pr.row(res["A"]), pr.row(res["B"])
    return {"pair": var, "base": base, "rep": rep, "A": ra, "B": rb,
            "ratio_p50": (rb["p50"] / ra["p50"]) if ra["p50"] and rb["p50"] else None,
            "ratio_render": (rb["render_p50_us"] / ra["render_p50_us"]) if ra["render_p50_us"] and rb["render_p50_us"] else None}


def report(path):
    rows = [json.loads(line) for line in open(path)]
    out = ["| variant vs base | reps | B/A frame p50 (median, min-max) | B/A render p50 (median) | A p50 ms | B p50 ms | others (max) |",
           "|---|---|---|---|---|---|---|"]
    by = {}
    for r in rows:
        by.setdefault(r["pair"], []).append(r)
    for k, rs in by.items():
        rp = [r["ratio_p50"] for r in rs if r["ratio_p50"]]
        rr = [r["ratio_render"] for r in rs if r["ratio_render"]]
        if not rp:
            continue
        out.append(f"| {k} vs {rs[0]['base']} | {len(rp)} | {statistics.median(rp):.2f} ({min(rp):.2f}-{max(rp):.2f}) | "
                   f"{statistics.median(rr):.2f} | {statistics.median([r['A']['p50'] for r in rs]):.1f} | "
                   f"{statistics.median([r['B']['p50'] for r in rs]):.1f} | {max(max(r['A']['others'], r['B']['others']) for r in rs)} |")
    return "\n".join(out)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--pairs", default="feat_novol,feat_noprepass,feat_nocel,feat_post_x4,feat_halfres")
    ap.add_argument("--base", default="feat_base")
    ap.add_argument("--reps", type=int, default=3)
    ap.add_argument("--label", default="m3_night")
    ap.add_argument("--scenario", default="perf_sweep")
    ap.add_argument("--mission", type=int, default=3)
    ap.add_argument("--night", action="store_true")
    ap.add_argument("--stress", type=int)
    ap.add_argument("--no-hud", action="store_true")
    ap.add_argument("--duration", type=float, default=10)
    ap.add_argument("--bin", default=None)
    ap.add_argument("--report", action="store_true")
    a = ap.parse_args()
    out = os.path.join(pr.ROOT, "artifacts", "perf", "paired", a.label)
    os.makedirs(out, exist_ok=True)
    path = os.path.join(out, "pairs.jsonl")
    if not a.report:
        for rep in range(a.reps):
            for var in a.pairs.split(","):
                r = run_pair(a.base, var, a, out, rep)
                with open(path, "a") as f:
                    f.write(json.dumps(r) + "\n")
                print(f"[paired] {var} rep{rep}: A p50 {pr.fmt(r['A']['p50'])} B p50 {pr.fmt(r['B']['p50'])} "
                      f"ratio {pr.fmt(r['ratio_p50'])} render ratio {pr.fmt(r['ratio_render'])}", flush=True)
    print(report(path))


if __name__ == "__main__":
    main()
