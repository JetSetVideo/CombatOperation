#!/usr/bin/env python3
"""Pacing A/B: interleaved runs of pacing variants, one variable at a time, appended to a JSONL.

stdlib only. Usage: python3 tools/perf/pacing_ab.py --rounds 6 [--bin artifacts/perf/bin/co_x] [--conds a,b]
Each round runs every condition once (interleaved, so sibling GPU load hits all conditions alike); every run row
records others_pre (other game instances at launch), gpu_pre (GPU Device Utilization % before launch), load1.
Output: artifacts/perf/pacing/ab.jsonl (+ harness output per run). Analyse with --report.

Clean-run protocol (PARENT rule): before every run, poll `pgrep -x combat_operation` every 20 s until no sibling game
process exists (max --quiet-max s, then the run is skipped); during the run the sampler watches for game processes
every 0.5 s; a run where one appeared (others_max > 0) is kept in the JSONL with clean=false and excluded from the
verdict table. Use a frozen binary copy (--bin artifacts/perf/bin/co_X) so our own process is not named
combat_operation and siblings rebuilding target/ cannot swap the binary mid-A/B.
"""
import argparse
import subprocess
import time
import json
import os
import statistics
import sys
import types

sys.path.insert(0, os.path.dirname(__file__))
import perf_run as pr  # noqa: E402

OLD = {"CO_UPDATE": "game", "CO_APPNAP": "1", "CO_FOCUS": "0"}
CONDS = {
    # name: (env, steal_focus_s, hide_s, vsync)
    "old_focused": (OLD, None, None, False),
    "old_unfocused": (OLD, 2.5, None, False),
    "new_unfocused": ({"CO_FOCUS": "0"}, 2.5, None, False),
    "new_default": ({}, None, None, False),
    "new_hidden": ({"CO_FOCUS": "0"}, None, 2.5, False),
    "old_hidden": (OLD, None, 2.5, False),
    "new_vsync": ({}, None, None, True),
    "new_unfocused_appnap": ({"CO_FOCUS": "0", "CO_APPNAP": "1"}, 2.5, None, False),
    # input-lag variants (frames between input sample and present)
    "new_nopipe": ({"CO_PIPELINED": "0"}, None, None, False),
    "new_lat1": ({"CO_FRAME_LATENCY": "1"}, None, None, False),
    "new_nopipe_lat1": ({"CO_PIPELINED": "0", "CO_FRAME_LATENCY": "1"}, None, None, False),
    "new_vsync_nopipe_lat1": ({"CO_PIPELINED": "0", "CO_FRAME_LATENCY": "1"}, None, None, True),
    # GPU feature cost (use with --mission/--night; knobs owned by RENDER, see plugins/render.rs env_flag)
    "feat_base": ({}, None, None, False),
    "feat_novol": ({"CO_RENDER_VOLUMETRIC": "0"}, None, None, False),
    "feat_noprepass": ({"CO_RENDER_PREPASS": "0"}, None, None, False),
    "feat_nocel": ({"CO_RENDER_CEL": "0"}, None, None, False),
    "feat_post_x4": ({"CO_RENDER_POST_REPEAT": "4"}, None, None, False),
    "feat_halfres": ({}, None, None, False, 800),
}


def siblings():
    """Sibling game processes (`pgrep -x combat_operation`) plus any other frozen perf copy (co_* in perf/bin)."""
    out = subprocess.run(["pgrep", "-x", "combat_operation"], capture_output=True, text=True).stdout
    return sorted(set(int(x) for x in out.split() if x.isdigit()) | set(pr.other_instances(-1)))


def wait_idle(max_s, poll=20):
    """Return seconds waited until no `combat_operation` process runs, or -1 on timeout."""
    t0 = time.time()
    while True:
        if not siblings():
            return round(time.time() - t0, 1)
        if time.time() - t0 > max_s:
            return -1
        time.sleep(poll)


def report(path, include_dirty=False):
    rows = [json.loads(line) for line in open(path)]
    n_all = len(rows)
    if not include_dirty:
        rows = [r for r in rows if r.get("clean")]
    counts = {}
    for r in rows:
        counts[r["cond"]] = counts.get(r["cond"], 0) + 1
    out = ["| condition | gpu_pre bucket | n | p50 ms (median) | p95 ms (median) | over16.8 % | render p50 µs | "
           "main p50 µs | unfocused % | others_pre (mean) |", "|---|---|---|---|---|---|---|---|---|---|"]
    groups = {}
    for r in rows:
        b = "quiet(<30%)" if (r.get("gpu_pre") or 0) < 30 else ("busy(30-80%)" if r["gpu_pre"] < 80 else "saturated(>=80%)")
        groups.setdefault((r["cond"], b), []).append(r)
    for (c, b), rs in sorted(groups.items()):
        ok = [r for r in rs if isinstance(r.get("p50"), (int, float))]
        if not ok:
            continue
        med = lambda k: statistics.median([r[k] for r in ok if isinstance(r.get(k), (int, float))] or [0])
        over = statistics.median([100.0 * r["over_16_8"] / max(1, r["frames"]) for r in ok])
        unf = statistics.median([100.0 * (r["unfocused"] or 0) / max(1, r["frames"]) for r in ok])
        oth = statistics.mean([r.get("others_pre") or 0 for r in ok])
        out.append(f"| {c} | {b} | {len(ok)} | {med('p50'):.2f} | {med('p95'):.2f} | {over:.0f} | {med('render_p50_us'):.0f} |"
                   f" {med('main_p50_us'):.0f} | {unf:.0f} | {oth:.1f} |")
    head = [f"rows: {n_all} total, {len(rows)} {'used' if include_dirty else 'clean'}; clean per condition: {counts}", ""]
    return "\n".join(head + out)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--rounds", type=int, default=6)
    ap.add_argument("--conds", default="old_focused,old_unfocused,new_unfocused,new_default,new_hidden")
    ap.add_argument("--bin", default=None)
    ap.add_argument("--scenario", default="tour")
    ap.add_argument("--duration", type=float, default=6)
    ap.add_argument("--out", default=os.path.join(pr.ROOT, "artifacts", "perf", "pacing"),
                    help="use a separate dir per experiment family, e.g. artifacts/perf/features_m7_night")
    ap.add_argument("--report", action="store_true")
    ap.add_argument("--mission", type=int)
    ap.add_argument("--night", action="store_true")
    ap.add_argument("--stress", type=int)
    ap.add_argument("--no-hud", action="store_true")
    ap.add_argument("--width", type=int)
    ap.add_argument("--include-dirty", action="store_true")
    ap.add_argument("--quiet-max", type=float, default=900, help="max seconds to wait for an idle machine per run")
    a = ap.parse_args()
    path = os.path.join(a.out, "ab.jsonl")
    if a.report:
        print(report(path, a.include_dirty))
        return
    os.makedirs(a.out, exist_ok=True)
    n0 = sum(1 for _ in open(path)) if os.path.exists(path) else 0
    for rnd in range(a.rounds):
        for c in a.conds.split(","):
            env, steal, hide, vsync = CONDS[c][:4]
            width = CONDS[c][4] if len(CONDS[c]) > 4 else a.width
            ns = types.SimpleNamespace(scenario=a.scenario, mission=a.mission, night=a.night, stress=a.stress,
                                       no_hud=a.no_hud, duration=a.duration, shot_every=0, width=width,
                                       height=(width * 9 // 16) if width else 900, vsync=vsync,
                                       timeout=120, quiet=0, steal_focus=steal, hide=hide, front=False, bin=a.bin)
            run_dir = os.path.join(a.out, f"{c}_{n0 + rnd}")
            waited = wait_idle(a.quiet_max)
            if waited < 0:
                print(f"[ab] {c} r{n0 + rnd}: SKIPPED, machine never idle within {a.quiet_max}s", flush=True)
                continue
            r = pr.run_once(ns, run_dir, env)
            clean = r["other_instances_max"] == 0 and r.get("others_pre", 0) == 0 and not siblings()
            row = pr.row(r)
            row.update({"cond": c, "round": n0 + rnd, "others_pre": r.get("others_pre"), "bin": a.bin or pr.BIN,
                        "clean": clean, "idle_wait_s": waited,
                        "pacing": (r["summary"] or {}).get("pacing")})
            with open(path, "a") as f:
                f.write(json.dumps(row) + "\n")
            print(f"[ab] {c} r{n0 + rnd}: p50={pr.fmt(row['p50'])} p95={pr.fmt(row['p95'])} render={pr.fmt(row['render_p50_us'])}"
                  f" unf={row['unfocused']} others_pre={row['others_pre']} gpu_pre={row['gpu_pre']} clean={clean}", flush=True)
    print(report(path))


if __name__ == "__main__":
    main()
