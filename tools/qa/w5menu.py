#!/usr/bin/env python3
"""VERIFY3 wave 5 — front-end checks (A1/A2/A3) on any build, one instance at a time.

  python3 tools/qa/w5menu.py <tag> [--base] [--flows 1,11,12] [--env K=V ...]

Into ~/.hermes/cache/scratch/verify3/<tag>/ and artifacts/qa-wave5/VERIFY3/<tag>/:
  menu_empty.png   (fresh CO_PROGRESS_DIR)
  menu_seeded.png  (seeded progress.json: M1 absent = never, M2 attempted, M3 completed 3/4, M4 all 4/4 objectives)
  menu_corrupt.png (progress.json = garbage -> expect progress.corrupt-*.json backup, no panic)
  flow_<N>/        (CO_FLOW_TEST round trip for each N: menu.png, debrief.png, menu_after.png, flow_done.json, secs)
Prints one JSON summary line (also appended to artifacts/qa/w5/menu_<tag>.jsonl).
"""
import json
import os
import shutil
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BASE = os.path.expanduser("~/.hermes/cache/scratch/v5base")
SEED = {"version": 1, "missions": {
    "2": {"attempts": 3, "completions": 0, "best_time_s": 0.0, "best_score": 1200, "accuracy": 0.21, "kills": 2,
          "headshots": 0, "objectives_done": 1, "objectives_total": 4, "deaths": 3, "last_played": 1798300000},
    "3": {"attempts": 2, "completions": 1, "best_time_s": 412.5, "best_score": 5400, "accuracy": 0.44, "kills": 7,
          "headshots": 2, "objectives_done": 3, "objectives_total": 4, "deaths": 1, "last_played": 1798350000},
    "4": {"attempts": 5, "completions": 2, "best_time_s": 287.25, "best_score": 9100, "accuracy": 0.63, "kills": 11,
          "headshots": 6, "objectives_done": 4, "objectives_total": 4, "deaths": 2, "last_played": 1798390000}}}


def menu_shot(binp, cwd, env, prog, png, log):
    e = dict(os.environ, CO_PROGRESS_DIR=prog, CO_MENU_SHOT=png, **env)
    t0 = time.time()
    with open(log, "w") as f:
        p = subprocess.run([binp, "--width", "960", "--height", "540"], cwd=cwd, env=e, stdout=f, stderr=subprocess.STDOUT)
    txt = open(log, errors="replace").read()
    return {"rc": p.returncode, "secs": round(time.time() - t0, 1), "png": os.path.exists(png), "panic": "panicked" in txt}


def flow(binp, cwd, env, d, mission):
    shutil.rmtree(d, ignore_errors=True)
    os.makedirs(d)
    e = dict(os.environ, CO_FLOW_TEST=d, CO_PROGRESS_DIR=os.path.join(d, "prog"), CO_FLOW_TEST_MISSION=str(mission), **env)
    t0 = time.time()
    log = open(os.path.join(d, "run.log"), "w")
    subprocess.Popen([binp, "--width", "960", "--height", "540"], cwd=cwd, env=e, stdout=log, stderr=subprocess.STDOUT)
    done = os.path.join(d, "flow_done.json")
    while time.time() - t0 < 120 and not os.path.exists(done):
        time.sleep(1)
    time.sleep(1)
    r = {"mission": mission, "secs": round(time.time() - t0, 1), "done": os.path.exists(done),
         "pngs": sorted(f for f in os.listdir(d) if f.endswith(".png"))}
    if r["done"]:
        j = json.load(open(done))
        mp = (j.get("progress") or {}).get("missions", {}).get(str(mission), {})
        r["progress"] = mp
        r["fields"] = len(mp)
    txt = open(os.path.join(d, "run.log"), errors="replace").read()
    if not r["done"]:
        # kill only OUR children: the menu logs "[menu] launched [...] as pid N" (never pkill by args: siblings run too)
        import re
        for pid in re.findall(r"as pid (\d+)", txt):
            subprocess.run(["kill", pid], capture_output=True)
        r["killed_children"] = re.findall(r"as pid (\d+)", txt)
    r["panic"] = "panicked" in txt
    return r


def main(a):
    tag = a[0]
    base = "--base" in a
    flows = [1, 11, 12]
    env = {}
    i = 1
    while i < len(a):
        if a[i] == "--flows":
            flows = [int(x) for x in a[i + 1].split(",")]; i += 2
        elif a[i] == "--env":
            k, v = a[i + 1].split("=", 1); env[k] = v; i += 2
        else:
            i += 1
    tree = BASE if base else ROOT
    binp = os.path.join(tree, "target/debug/combat_operation")
    s = os.path.expanduser(f"~/.hermes/cache/scratch/verify3/{tag}")
    art = os.path.join(ROOT, "artifacts/qa-wave5/VERIFY3", tag)
    shutil.rmtree(s, ignore_errors=True)
    os.makedirs(s)
    os.makedirs(art, exist_ok=True)
    out = {"tag": tag, "time": time.strftime("%H:%M:%S"), "base": base,
           "bin": time.strftime("%H:%M:%S", time.localtime(os.path.getmtime(binp)))}
    os.makedirs(f"{s}/p_empty")
    out["empty"] = menu_shot(binp, tree, env, f"{s}/p_empty", f"{s}/menu_empty.png", f"{s}/empty.log")
    os.makedirs(f"{s}/p_seed")
    json.dump(SEED, open(f"{s}/p_seed/progress.json", "w"))
    out["seeded"] = menu_shot(binp, tree, env, f"{s}/p_seed", f"{s}/menu_seeded.png", f"{s}/seeded.log")
    os.makedirs(f"{s}/p_bad")
    open(f"{s}/p_bad/progress.json", "w").write("{garbage")
    out["corrupt"] = menu_shot(binp, tree, env, f"{s}/p_bad", f"{s}/menu_corrupt.png", f"{s}/corrupt.log")
    out["corrupt"]["backup"] = sorted(f for f in os.listdir(f"{s}/p_bad") if f != "progress.json")
    out["flows"] = [flow(binp, tree, env, f"{s}/flow_{m}", m) for m in flows]
    for f in ("menu_empty.png", "menu_seeded.png", "menu_corrupt.png"):
        if os.path.exists(f"{s}/{f}"):
            shutil.copy(f"{s}/{f}", art)
    for m in flows:
        for f in ("menu.png", "debrief.png", "menu_after.png", "flow_done.json"):
            p = f"{s}/flow_{m}/{f}"
            if os.path.exists(p):
                shutil.copy(p, os.path.join(art, f"flow{m}_{f}"))
    os.makedirs(os.path.join(ROOT, "artifacts/qa/w5"), exist_ok=True)
    with open(os.path.join(ROOT, "artifacts/qa/w5", f"menu_{tag}.jsonl"), "a") as f:
        f.write(json.dumps(out) + "\n")
    print(json.dumps(out))


if __name__ == "__main__":
    main(sys.argv[1:])
