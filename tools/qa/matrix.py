#!/usr/bin/env python3
"""QA test matrix (Tester C): run many scenarios through the harness, index runs, then rebuild the dashboard.

Usage:
  NOTE: values starting with "--" need "=": --extra="--stress 30 --no-hud"
  python3 tools/qa/matrix.py --tag cp1 [--rep 2] [--only tour,maps_overview_3] [--skip-build]
                             [--extra "--no-hud"] [--set all|qa|maps|lanes|stress] [--max-s 120]
Each run: rebuild (once per matrix unless --build-each), then
  ./target/debug/combat_operation --scenario <s> --shots artifacts/shots/w1b-qa/matrix-<tag>/<s>_r<k> <extra>
Writes one JSON line per run to artifacts/qa/runs.jsonl (scenario, args, uptime load, exit code, wall s, stderr tail)
so tools/qa/collect.py maps runs to scenarios exactly. Never uses `timeout` (macOS): python subprocess timeout.
"""
import argparse
import glob
import json
import os
import subprocess
import sys
import time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
BIN = os.path.join(ROOT, "target/debug/combat_operation")


def scenarios(which):
    names = sorted(os.path.splitext(os.path.basename(p))[0] for p in glob.glob(os.path.join(ROOT, "crates/co_game/scenarios/*.json")))
    if which == "all":
        return names
    if which == "qa":
        return [n for n in names if n.startswith("qa_")]
    if which == "maps":
        return [n for n in names if n.startswith("maps_overview_")]
    if which == "lanes":
        return [n for n in names if not n.startswith("qa_") and not n.startswith("maps_overview_")]
    raise SystemExit("unknown set " + which)


def uptime():
    try:
        return subprocess.run(["uptime"], capture_output=True, text=True).stdout.strip()
    except Exception:
        return "?"


def build():
    t0 = time.time()
    p = subprocess.run(["cargo", "build", "-p", "co_game"], cwd=ROOT, capture_output=True, text=True,
                       env=dict(os.environ, NO_COLOR="1"))
    errs = [l for l in p.stderr.splitlines() if l.startswith("error")]
    print("build rc=%d %.0fs errors=%d" % (p.returncode, time.time() - t0, len(errs)), flush=True)
    if p.returncode != 0:
        print("\n".join(p.stderr.splitlines()[-30:]))
    return p.returncode == 0


def run_one(name, shots, extra, max_s, tag, rep, env=None):
    os.makedirs(os.path.join(ROOT, shots), exist_ok=True)
    cmd = [BIN, "--scenario", name, "--shots", shots] + extra
    load = uptime()
    others = subprocess.run(["pgrep", "-f", "target/.*/combat_operation"], capture_output=True, text=True).stdout.split()
    t0 = time.time()
    rc, tail = None, ""
    try:
        p = subprocess.run(cmd, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=max_s,
                           env=dict(os.environ, **(env or {})))
        rc = p.returncode
        with open(os.path.join(ROOT, shots, "run.log"), "w") as lf:
            lf.write(p.stdout or "")
        err = (p.stdout or "").splitlines()
        tail = "\n".join([l for l in err if "panic" in l or "ERROR" in l or "error" in l][-6:])
    except subprocess.TimeoutExpired:
        rc = "timeout"
    wall = time.time() - t0
    summ = os.path.join(ROOT, shots, "summary.json")
    p50 = None
    if os.path.exists(summ):
        try:
            p50 = json.load(open(summ)).get("frame_time", {}).get("ms_p50")
        except Exception:
            pass
    rec = {"tag": tag, "rep": rep, "scenario": name, "shots": shots, "args": extra, "env": env or {}, "rc": rc, "wall_s": round(wall, 1),
           "uptime": load, "other_instances": len(others), "p50": p50, "summary": os.path.exists(summ), "stderr_tail": tail, "at": time.strftime("%H:%M:%S")}
    with open(os.path.join(ROOT, "artifacts/qa/runs.jsonl"), "a") as f:
        f.write(json.dumps(rec) + "\n")
    print("%-24s r%d rc=%s wall=%.0fs p50=%s %s" % (name, rep, rc, wall, None if p50 is None else round(p50, 1),
          ("PANIC: " + tail.replace("\n", " | ")[:300]) if tail else ""), flush=True)
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--tag", required=True)
    ap.add_argument("--rep", type=int, default=1)
    ap.add_argument("--set", default="all")
    ap.add_argument("--only", default="")
    ap.add_argument("--extra", default="")
    ap.add_argument("--max-s", type=int, default=150)
    ap.add_argument("--skip-build", action="store_true")
    ap.add_argument("--env", action="append", default=[], help="K=V passed to the game (e.g. CO_BAL_DEBUG=1)")
    ap.add_argument("--build-each", action="store_true")
    a = ap.parse_args()
    os.makedirs(os.path.join(ROOT, "artifacts/qa"), exist_ok=True)
    names = [n for n in a.only.split(",") if n] or scenarios(a.set)
    extra = a.extra.split() if a.extra else []
    if not a.skip_build and not build():
        print("BUILD FAILED: matrix aborted (do not run a stale binary)")
        return 2
    bad = []
    for rep in range(1, a.rep + 1):
        for n in names:
            if a.build_each and not build():
                return 2
            sub = "%s_r%d" % (n, rep) + ("_" + "_".join(x.strip("-") for x in extra) if extra else "")
            rec = run_one(n, "artifacts/shots/w1b-qa/matrix-%s/%s" % (a.tag, sub), extra, a.max_s, a.tag, rep,
                          dict(e.split("=", 1) for e in a.env))
            if rec["rc"] != 0 or not rec["summary"]:
                bad.append(rec)
    subprocess.run([sys.executable, os.path.join(ROOT, "tools/qa/collect.py")], cwd=ROOT)
    print("matrix %s done: %d runs, %d failed: %s" % (a.tag, len(names) * a.rep, len(bad),
          ", ".join("%s(rc=%s)" % (b["scenario"], b["rc"]) for b in bad)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
