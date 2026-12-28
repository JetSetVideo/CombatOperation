#!/usr/bin/env python3
"""VERIFY3 wave 5 — run one harness scenario into ~/.hermes/cache/scratch/verify3/<tag> and log it.

  python3 tools/qa/w5run.py --scen tour --mission 7 --tag base/tour_m7 [--env K=V ...] [--extra="--no-hud"]
      [--full] [--base]   (--base = frozen HEAD-0468878 build in ~/.hermes/cache/scratch/v5base, cwd there too)
      [--bin PATH --cwd DIR] [--max-siblings N]

Like w3run.py (960x540 window = 1920x1080 PNGs on Retina) but: logs to artifacts/qa/w5/runs.jsonl with the binary
mtime AND the newest source mtime under crates/ (so a PASS can be checked against the files it covers), and runs with
cwd = the tree the binary was built from (bots.rs reads crates/co_game/scenarios/mission_<id>_run.json relative to cwd).
"""
import argparse
import json
import os
import shlex
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCRATCH = os.path.expanduser("~/.hermes/cache/scratch/verify3")
BASE = os.path.expanduser("~/.hermes/cache/scratch/v5base")
RUNS = os.path.join(ROOT, "artifacts/qa/w5/runs.jsonl")


def siblings():
    r = subprocess.run(["pgrep", "-x", "combat_operation"], capture_output=True, text=True)
    return len(r.stdout.split())


def newest_src(tree):
    best, path = 0.0, ""
    for d, _, fs in os.walk(os.path.join(tree, "crates")):
        if "/target" in d:
            continue
        for f in fs:
            if f.endswith((".rs", ".wgsl", ".json", ".toml")):
                p = os.path.join(d, f)
                m = os.path.getmtime(p)
                if m > best:
                    best, path = m, p
    return best, path


def run(scen, tag, mission=None, env=None, extra=None, full=False, binary=None, cwd=None, max_siblings=99, base=False):
    if base:
        binary = binary or os.path.join(BASE, "target/debug/combat_operation")
        cwd = cwd or BASE
    binary = binary or os.path.join(ROOT, "target/debug/combat_operation")
    cwd = cwd or ROOT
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
    src_m, src_p = newest_src(cwd)
    t0 = time.time()
    with open(os.path.join(out, "run.log"), "w") as log:
        log.write("# " + " ".join(f"{k}={v}" for k, v in (env or {}).items()) + " " + shlex.join(cmd) + "\n")
        log.flush()
        p = subprocess.run(["caffeinate", "-i"] + cmd, env=e, stdout=log, stderr=subprocess.STDOUT, cwd=cwd)
    txt = open(os.path.join(out, "run.log"), errors="replace").read()
    rec = {
        "time": time.strftime("%H:%M:%S"), "tag": tag, "scenario": scen, "mission": mission, "env": env or {},
        "extra": extra or [], "rc": p.returncode, "secs": round(time.time() - t0, 1), "summary": "[harness] SUMMARY" in txt,
        "panic": "panicked" in txt, "load": round(load0, 1), "siblings": sib0, "base": base,
        "bin_mtime": time.strftime("%H:%M:%S", time.localtime(os.path.getmtime(binary))),
        "newest_src": time.strftime("%H:%M:%S", time.localtime(src_m)), "newest_src_path": os.path.relpath(src_p, cwd),
        "bin_older_than_src": os.path.getmtime(binary) < src_m,
        "pngs": len([f for f in os.listdir(out) if f.endswith(".png")]), "dir": out,
    }
    os.makedirs(os.path.dirname(RUNS), exist_ok=True)
    with open(RUNS, "a") as f:
        f.write(json.dumps(rec) + "\n")
    print(f"[w5run] {tag} {scen} m={mission} rc={p.returncode} summary={rec['summary']} panic={rec['panic']} "
          f"{rec['secs']}s pngs={rec['pngs']} load={rec['load']} sib={sib0} bin={rec['bin_mtime']} "
          f"src={rec['newest_src']} stale_bin={rec['bin_older_than_src']}", flush=True)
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
    ap.add_argument("--base", action="store_true")
    ap.add_argument("--bin")
    ap.add_argument("--cwd")
    ap.add_argument("--max-siblings", type=int, default=99)
    a = ap.parse_args()
    env = dict(kv.split("=", 1) for kv in a.env)
    rec = run(a.scen, a.tag, a.mission, env, shlex.split(a.extra), a.full, a.bin, a.cwd, a.max_siblings, a.base)
    sys.exit(0 if rec["summary"] else 1)


if __name__ == "__main__":
    main()
