#!/usr/bin/env python3
"""Run a Combat Operation harness scenario N times and tabulate frame pacing + system costs.

stdlib only. Usage (from the repo root):
  python3 tools/perf/perf_run.py --scenario tour --runs 3 --label baseline [--mission 3 --night --stress 30 --no-hud]
         [--duration 10] [--width 1600 --height 900] [--env CO_UPDATE=game] [--build]
Writes artifacts/perf/<label>/runs.json + table.md (+ the harness shots/metrics under run_<i>/).
Per run it also samples the machine: 1-min load, other combat_operation instances alive (GPU contention), and
whether the harness window stayed focused (from summary.json `window`).
"""
import argparse
import json
import os
import statistics
import subprocess
import sys
import threading
import time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
BIN = os.path.join(ROOT, "target", "debug", "combat_operation")


def load1():
    out = subprocess.run(["sysctl", "-n", "vm.loadavg"], capture_output=True, text=True).stdout
    try:
        return float(out.strip().strip("{}").split()[0])
    except (ValueError, IndexError):
        return -1.0


def gpu_util():
    """Apple GPU 'Device Utilization %' from IOAccelerator PerformanceStatistics (no sudo). -1 if unavailable."""
    out = subprocess.run(["ioreg", "-r", "-d", "1", "-w", "0", "-c", "IOAccelerator"], capture_output=True, text=True).stdout
    key = '"Device Utilization %"='
    i = out.find(key)
    if i < 0:
        return -1
    num = ""
    for ch in out[i + len(key):]:
        if not ch.isdigit():
            break
        num += ch
    return int(num) if num else -1


def other_instances(own_pid):
    """Other running game processes (they share the GPU and the WindowServer). Matches the executable name
    (`combat_operation`, or frozen copies `co_*` under artifacts/perf/bin), not shell wrappers that mention it."""
    out = subprocess.run(["ps", "-Ao", "pid=,comm="], capture_output=True, text=True).stdout
    pids = []
    for line in out.splitlines():
        parts = line.strip().split(None, 1)
        if len(parts) != 2 or not parts[0].isdigit():
            continue
        name = os.path.basename(parts[1])
        if name == "combat_operation" or (name.startswith("co_") and "/artifacts/perf/bin/" in parts[1]):
            pids.append(int(parts[0]))
    me = os.getpid()
    return [p for p in pids if p not in (own_pid, me)]


def frontmost_app():
    r = subprocess.run(["osascript", "-e", 'tell application "System Events" to get name of first process whose frontmost is true'],
                       capture_output=True, text=True)
    return r.stdout.strip() or "?"


def osa(script):
    subprocess.run(["osascript", "-e", script], capture_output=True, text=True)


def steal_focus():
    """Controlled variable for the pacing A/B: make another app frontmost (game window stays visible)."""
    osa('tell application "Finder" to activate')


def hide_game(pid):
    """Controlled variable: hide OUR game process only (window not on screen); siblings are untouched."""
    osa(f'tell application "System Events" to set visible of (first process whose unix id is {pid}) to false')


def wait_quiet(max_s):
    """Wait until no other game instance runs (GPU/WindowServer contention), up to max_s seconds."""
    t0 = time.time()
    while time.time() - t0 < max_s:
        if not other_instances(-1):
            return round(time.time() - t0, 1)
        time.sleep(2)
    return -1


def build():
    r = subprocess.run(["cargo", "build", "-p", "co_game"], cwd=ROOT, env={**os.environ, "NO_COLOR": "1"},
                       capture_output=True, text=True)
    if r.returncode != 0:
        sys.stderr.write(r.stderr[-4000:])
        raise SystemExit("build failed")


def run_once(args, out_dir, env_extra):
    cmd = [getattr(args, "bin", None) or BIN, "--scenario", args.scenario, "--shots", out_dir, "--shot-every", str(args.shot_every)]
    if args.mission is not None:
        cmd += ["--mission", str(args.mission)]
    if args.night:
        cmd += ["--night"]
    if args.stress is not None:
        cmd += ["--stress", str(args.stress)]
    if args.no_hud:
        cmd += ["--no-hud"]
    if args.duration is not None:
        cmd += ["--duration", str(args.duration)]
    if args.width:
        cmd += ["--width", str(args.width), "--height", str(args.height)]
    if args.vsync:
        cmd += ["--vsync"]
    env = {**os.environ, **env_extra}
    os.makedirs(out_dir, exist_ok=True)
    waited = wait_quiet(args.quiet) if args.quiet > 0 else 0
    gpu_pre = []
    for _ in range(3):
        gpu_pre.append(gpu_util())
        time.sleep(0.3)
    l0 = load1()
    others_pre = len(other_instances(-1))
    t0 = time.time()
    log = open(os.path.join(out_dir, "stdout.log"), "w")
    p = subprocess.Popen(cmd, cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT)
    samples = {"others": [], "load": [], "front": [], "gpu": []}

    def sampler():
        i = 0
        stolen = hidden = False
        while p.poll() is None:
            el = time.time() - t0
            if args.steal_focus is not None and not stolen and el >= args.steal_focus:
                steal_focus()
                stolen = True
            if args.hide is not None and not hidden and el >= args.hide:
                hide_game(p.pid)
                hidden = True
            samples["others"].append(len(other_instances(p.pid)))
            samples["load"].append(load1())
            samples["gpu"].append(gpu_util())
            if i % 4 == 2 and args.front:
                samples["front"].append(frontmost_app())
            i += 1
            time.sleep(0.5)

    th = threading.Thread(target=sampler, daemon=True)
    th.start()
    try:
        rc = p.wait(timeout=args.timeout)
    except subprocess.TimeoutExpired:
        p.kill()
        rc = -9
    th.join(timeout=2)
    log.close()
    wall = time.time() - t0
    summ_path = os.path.join(out_dir, "summary.json")
    summ = json.load(open(summ_path)) if os.path.exists(summ_path) else None
    return {
        "cmd": " ".join(cmd), "env": env_extra, "rc": rc, "wall_s": round(wall, 1), "load1_start": l0,
        "load1_max": max(samples["load"] or [l0]), "other_instances_max": max(samples["others"] or [0]),
        "other_instances_mean": round(statistics.mean(samples["others"]), 2) if samples["others"] else 0,
        "frontmost": sorted(set(samples["front"])), "quiet_wait_s": waited, "summary": summ,
        "gpu_util_pre": round(statistics.mean(gpu_pre), 1), "others_pre": others_pre,
        "gpu_util_mean": round(statistics.mean(samples["gpu"]), 1) if samples["gpu"] else -1,
    }


def g(d, *path, default=None):
    for k in path:
        if d is None:
            return default
        d = d.get(k) if isinstance(d, dict) else None
    return default if d is None else d


def row(r):
    s = r["summary"] or {}
    ft = s.get("frame_time") or {}
    win = s.get("window") or {}
    return {
        "p50": ft.get("ms_p50"), "p95": ft.get("ms_p95"), "p99": ft.get("ms_p99"), "max": ft.get("ms_max"),
        "over_16_8": ft.get("over_16_8ms"), "over_33": ft.get("over_33ms"), "frames": ft.get("frames"),
        "main_p50_us": g(s, "main_update_us", "p50"), "main_p95_us": g(s, "main_update_us", "p95"),
        "gap_p50_us": g(s, "gap_us", "p50"),
        "render_p50_us": g(s, "render_cpu_us", "p50"), "acquire_p50_us": g(s, "render_acquire_us", "p50"),
        "prepare_p50_us": g(s, "render_prepare_us", "p50"), "encode_p50_us": g(s, "render_encode_present_us", "p50"),
        "in2present_p50_ms": g(s, "input_to_present_ms", "p50"), "in2present_p95_ms": g(s, "input_to_present_ms", "p95"),
        "in2present_frames_p50": g(s, "input_to_present_frames", "p50"),
        "fire2present_ms": g(s, "fire_to_present_ms", "p50"),
        "focused": win.get("focused_frames"), "unfocused": win.get("unfocused_frames"), "occluded": win.get("occluded_frames"),
        "load1": r["load1_start"], "others": r["other_instances_max"], "gpu_pre": r.get("gpu_util_pre"),
        "gpu_run": r.get("gpu_util_mean"), "valid": g(s, "contention", "valid_perf"), "rc": r["rc"],
    }


def fmt(v):
    if v is None:
        return "-"
    if isinstance(v, float):
        return f"{v:.1f}" if abs(v) >= 10 else f"{v:.2f}"
    return str(v)


COLS = ["p50", "p95", "p99", "max", "over_16_8", "over_33", "frames", "main_p50_us", "main_p95_us", "gap_p50_us",
        "render_p50_us", "acquire_p50_us", "prepare_p50_us", "encode_p50_us", "in2present_p50_ms", "in2present_p95_ms",
        "in2present_frames_p50", "fire2present_ms", "focused", "unfocused", "occluded", "load1", "others", "gpu_pre", "gpu_run", "valid", "rc"]


def us_table(runs):
    keys = sorted({k for r in runs for k in (g(r, "summary", "counters_us", default={}) or {})})
    lines = ["| counter | mean µs | p50 µs | p95 µs | max µs |", "|---|---|---|---|---|"]
    agg = {}
    for k in keys:
        vals = [g(r, "summary", "counters_us", k) for r in runs]
        vals = [v for v in vals if v]
        if not vals:
            continue
        a = {m: statistics.mean(v[m] for v in vals) for m in ("mean", "p50", "p95")}
        a["max"] = max(v["max"] for v in vals)
        agg[k] = a
    for k, a in sorted(agg.items(), key=lambda kv: -kv[1]["mean"]):
        lines.append(f"| {k} | {a['mean']:.1f} | {a['p50']:.1f} | {a['p95']:.1f} | {a['max']:.1f} |")
    return lines, agg


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scenario", default="tour")
    ap.add_argument("--runs", type=int, default=3)
    ap.add_argument("--label", required=True)
    ap.add_argument("--out", default=None)
    ap.add_argument("--mission", type=int)
    ap.add_argument("--night", action="store_true")
    ap.add_argument("--stress", type=int)
    ap.add_argument("--no-hud", action="store_true")
    ap.add_argument("--duration", type=float)
    ap.add_argument("--shot-every", type=float, default=0)
    ap.add_argument("--width", type=int)
    ap.add_argument("--height", type=int, default=900)
    ap.add_argument("--vsync", action="store_true")
    ap.add_argument("--env", action="append", default=[], help="KEY=VAL for the game process")
    ap.add_argument("--build", action="store_true")
    ap.add_argument("--front", action="store_true", help="sample the frontmost app (osascript)")
    ap.add_argument("--timeout", type=float, default=240)
    ap.add_argument("--quiet", type=float, default=0, help="wait up to S seconds for no other game instance")
    ap.add_argument("--bin", default=None, help="binary to run (default target/debug/combat_operation); copy it to "
                    "artifacts/perf/bin/ to A/B a frozen build while siblings rebuild the shared target")
    ap.add_argument("--steal-focus", type=float, default=None, help="activate Finder S seconds after launch")
    ap.add_argument("--hide", type=float, default=None, help="hide the game app S seconds after launch")
    args = ap.parse_args()
    if args.build:
        build()
    out = args.out or os.path.join(ROOT, "artifacts", "perf", args.label)
    os.makedirs(out, exist_ok=True)
    env_extra = dict(e.split("=", 1) for e in args.env)
    runs = []
    for i in range(args.runs):
        r = run_once(args, os.path.join(out, f"run_{i}"), env_extra)
        runs.append(r)
        print(f"[perf] {args.label} run {i}: " + " ".join(f"{k}={fmt(v)}" for k, v in row(r).items()), flush=True)
    rows = [row(r) for r in runs]
    md = [f"# perf: {args.label}", "", f"`{runs[0]['cmd']}` env={env_extra}", "",
          "| run | " + " | ".join(COLS) + " |", "|---" * (len(COLS) + 1) + "|"]
    for i, rw in enumerate(rows):
        md.append(f"| {i} | " + " | ".join(fmt(rw[c]) for c in COLS) + " |")
    med = {c: statistics.median([rw[c] for rw in rows if isinstance(rw[c], (int, float))] or [0]) for c in COLS}
    md.append("| median | " + " | ".join(fmt(med[c]) for c in COLS) + " |")
    ul, agg = us_table(runs)
    md += ["", "## `*_us` telemetry (mean over runs of per-run stats)", ""] + ul
    json.dump({"label": args.label, "args": vars(args), "runs": runs, "rows": rows, "median": med, "counters_us": agg},
              open(os.path.join(out, "runs.json"), "w"), indent=1)
    open(os.path.join(out, "table.md"), "w").write("\n".join(md) + "\n")
    print("\n".join(md[:len(rows) + 6]))
    print(f"[perf] wrote {out}/runs.json and table.md")


if __name__ == "__main__":
    main()
