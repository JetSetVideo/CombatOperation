#!/usr/bin/env python3
"""VERIFY wave 3 — run one harness scenario into the scratch tree and log it.

  python3 tools/qa/w3run.py --scen qa_w3_reel --mission 7 --tag reel_v3a/m7 [--env K=V ...] [--extra="--night"]
      [--full]   (default size instead of --width 960 --height 540 = 1920x1080 PNGs on the Retina screen)
      [--bin PATH] (frozen binary; default target/debug/combat_operation)

Output: ~/.hermes/cache/scratch/verify/<tag>/ (PNGs, metrics.jsonl, summary.json, run.log);
one JSON line appended to artifacts/qa/w3/runs.jsonl (binary mtime, load, siblings, rc, SUMMARY seen).
Stdlib only. Never runs two instances at once by itself; waits (max 10 min) while >= --max-siblings run.
"""
import argparse
import json
import os
import shlex
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCRATCH = os.path.expanduser("~/.hermes/cache/scratch/verify")
RUNS = os.path.join(ROOT, "artifacts/qa/w3/runs.jsonl")


def siblings():
    r = subprocess.run(["pgrep", "-x", "combat_operation"], capture_output=True, text=True)
    return len([p for p in r.stdout.split() if p])


def run(scen, tag, mission=None, env=None, extra=None, full=False, binary=None, max_siblings=99):
    binary = binary or os.path.join(ROOT, "target/debug/combat_operation")
    out = os.path.join(SCRATCH, tag)
    os.makedirs(out, exist_ok=True)
    for f in os.listdir(out):
        if f.endswith(".png") or f in ("metrics.jsonl", "summary.json"):
            os.remove(os.path.join(out, f))
    t_wait = time.time()
    while siblings() >= max_siblings and time.time() - t_wait < 600:
        time.sleep(5)
    cmd = [binary, "--scenario", scen, "--shots", out]
    if mission is not None:
        cmd += ["--mission", str(mission)]
    if not full:
        cmd += ["--width", "960", "--height", "540"]
    cmd += list(extra or [])
    e = dict(os.environ)
    e.update(env or {})
    load0 = os.getloadavg()[0]
    sib0 = siblings()
    t0 = time.time()
    with open(os.path.join(out, "run.log"), "w") as log:
        log.write("# " + " ".join(f"{k}={v}" for k, v in (env or {}).items()) + " " + shlex.join(cmd) + "\n")
        log.flush()
        p = subprocess.run(["caffeinate", "-i"] + cmd, env=e, stdout=log, stderr=subprocess.STDOUT, cwd=ROOT)
    txt = open(os.path.join(out, "run.log"), errors="replace").read()
    rec = {
        "time": time.strftime("%H:%M:%S"), "tag": tag, "scenario": scen, "mission": mission, "env": env or {},
        "extra": extra or [], "rc": p.returncode, "secs": round(time.time() - t0, 1), "summary": "[harness] SUMMARY" in txt,
        "panic": "panicked" in txt, "load": round(load0, 1), "siblings": sib0,
        "bin_mtime": time.strftime("%H:%M:%S", time.localtime(os.path.getmtime(binary))),
        "pngs": len([f for f in os.listdir(out) if f.endswith(".png")]), "dir": out,
    }
    os.makedirs(os.path.dirname(RUNS), exist_ok=True)
    with open(RUNS, "a") as f:
        f.write(json.dumps(rec) + "\n")
    print(f"[w3run] {tag} {scen} m={mission} rc={p.returncode} summary={rec['summary']} panic={rec['panic']} "
          f"{rec['secs']}s pngs={rec['pngs']} load={rec['load']} sib={sib0} bin={rec['bin_mtime']}", flush=True)
    if rec["panic"]:
        for line in txt.splitlines():
            if "panicked" in line or "B0001" in line:
                print("   ", line[:300])
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scen", required=True)
    ap.add_argument("--tag", required=True)
    ap.add_argument("--mission", type=int)
    ap.add_argument("--env", action="append", default=[])
    ap.add_argument("--extra", default="")
    ap.add_argument("--full", action="store_true")
    ap.add_argument("--bin")
    a = ap.parse_args()
    env = dict(kv.split("=", 1) for kv in a.env)
    rec = run(a.scen, a.tag, a.mission, env, shlex.split(a.extra), a.full, a.bin)
    sys.exit(0 if rec["summary"] else 1)


if __name__ == "__main__":
    main()
