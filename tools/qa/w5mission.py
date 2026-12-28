#!/usr/bin/env python3
"""VERIFY3 wave 5 (from VERIFY2 w4mission.py) — mission runs (one instance at a time) with optional early stop on a height goal (H9 M10 roofs).

  python3 tools/qa/w5mission.py <tag> <mission> [<mission> ...] [--base] [--max-siblings N (default 1: wait up to 10 min while >= N run)] [--env K=V ...] [--until-y 3.5 --hold 3] [--max-s S (default: scenario duration + 120)] [--scen mission_<id>_run] [--bin PATH]

Output ~/.hermes/cache/scratch/verify3/<tag>/m<N>/ (debrief.json via CO_CAMPAIGN_END, trace.jsonl via CO_CAMPAIGN_TRACE,
a PNG every 15 s, run.log); one JSON line per mission appended to artifacts/qa/w5/missions_<tag>.log:
  completed / time_s / grade / alarm / damage, or stuck.json, plus the trace summary: max pos.y, seconds with pos.y >= until_y
  (first time reached), final pos. With --until-y the run is stopped (pkill) once pos.y >= until_y held for --hold s.
Waits while any other combat_operation instance runs (max 10 min) — mission runs are slow at > 1 sibling.
"""
import json
import os
import signal
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCRATCH = os.path.expanduser("~/.hermes/cache/scratch/verify3")
BASE = os.path.expanduser("~/.hermes/cache/scratch/v5base")


def siblings():
    r = subprocess.run(["pgrep", "-x", "combat_operation"], capture_output=True, text=True)
    return len(r.stdout.split())


def trace_rows(p):
    out = []
    if os.path.exists(p):
        for l in open(p, errors="replace"):
            try:
                out.append(json.loads(l))
            except Exception:
                pass
    return out


TREE = [ROOT]
BIN = [None]  # --bin PATH: a frozen binary copy (gate 6.0 baseline)


def scen_duration(scen):
    try:
        return float(json.load(open(os.path.join(TREE[0], "crates/co_game/scenarios", scen + ".json"))).get("duration") or 0)
    except Exception:
        return 0.0


def run(tag, m, until_y=None, hold=3.0, max_s=None, scen=None, base=False, max_sib=1, xenv=None):
    tree = BASE if base else ROOT
    # SETS4-R1 fix 1: a full run must never be cut by a short cap (a cut run reads as a false FAIL):
    # default cap = scenario duration + 120 s (2400 s if unknown); --until-y runs keep their explicit cap.
    TREE[0] = tree
    if max_s is None:
        d = scen_duration(scen or f"mission_{m}_run")
        max_s = d + 120.0 if d > 0 else 2400.0
    out = os.path.join(SCRATCH, tag, f"m{m}")
    os.makedirs(out, exist_ok=True)
    for f in os.listdir(out):
        os.remove(os.path.join(out, f))
    t_wait = time.time()
    while siblings() >= max_sib and time.time() - t_wait < 600:
        time.sleep(10)
    sib0 = siblings()
    binp = BIN[0] or os.path.join(tree, "target/debug/combat_operation")
    env = dict(os.environ, CO_CAMPAIGN_END=out, CO_CAMPAIGN_TRACE=os.path.join(out, "trace.jsonl"), **(xenv or {}))
    cmd = ["caffeinate", "-i", binp, "--scenario", scen or f"mission_{m}_run", "--shots", out, "--width", "960", "--height", "540"]
    t0 = time.time()
    log = open(os.path.join(out, "run.log"), "w")
    p = subprocess.Popen(cmd, env=env, stdout=log, stderr=subprocess.STDOUT, cwd=tree)
    reached_at, stopped = None, None
    while p.poll() is None:
        time.sleep(2)
        if time.time() - t0 > max_s:
            stopped = "max_s"
            break
        if until_y is not None:
            rows = trace_rows(os.path.join(out, "trace.jsonl"))
            hi = [r for r in rows if r.get("pos", [0, 0, 0])[1] >= until_y]
            if hi:
                # contiguous hold at the end of the trace
                last = rows[-1]
                run_hi, start = 0.0, None
                for r in reversed(rows):
                    if r.get("pos", [0, 0, 0])[1] >= until_y:
                        run_hi = last.get("real", 0) - r.get("real", 0)
                        start = r
                    else:
                        break
                if run_hi >= hold:
                    # SETS4-R1 fix 3: start of the held stretch that stopped the run (not the first-ever peak)
                    reached_at = start.get("run") if start else None
                    stopped = "goal"
                    break
    if p.poll() is None:
        subprocess.run(["pkill", "-f", out])
        try:
            p.send_signal(signal.SIGTERM)
            p.wait(10)
        except Exception:
            p.kill()
    log.close()
    rows = trace_rows(os.path.join(out, "trace.jsonl"))
    r = {"time": time.strftime("%H:%M:%S"), "mission": m, "wall_s": round(time.time() - t0), "siblings": sib0,
         "bin": time.strftime("%H:%M:%S", time.localtime(os.path.getmtime(binp))), "stopped": stopped, "base": base, "env": xenv or {}}
    dp = os.path.join(out, "debrief.json")
    if os.path.exists(dp):
        d = json.load(open(dp))
        r.update({k: d.get(k) for k in ("completed", "dead", "aborted", "time_s", "total", "grade", "alarm", "kills", "damage_taken")})
    else:
        r["debrief"] = "MISSING"
        sp = os.path.join(out, "stuck.json")
        if os.path.exists(sp):
            r["stuck"] = json.load(open(sp))
    if rows:
        ys = [x.get("pos", [0, 0, 0])[1] for x in rows]
        r["max_y"] = round(max(ys), 2)
        r["final_pos"] = rows[-1].get("pos")
        r["final_run_s"] = rows[-1].get("run")
        r["hp_min"] = min(x.get("hp", 100) for x in rows)
        if until_y is not None:
            r["until_y"] = until_y
            r["held_from_run_s"] = reached_at
            r["first_peak_run_s"] = next((x.get("run") for x in rows if x.get("pos", [0, 0, 0])[1] >= until_y), None)
            r["secs_above"] = round(sum(0.25 for y in ys if y >= until_y), 1)
    r["panic"] = "panicked" in open(os.path.join(out, "run.log"), errors="replace").read()
    os.makedirs(os.path.join(ROOT, "artifacts/qa/w5"), exist_ok=True)
    with open(os.path.join(ROOT, "artifacts/qa/w5", f"missions_{tag}.log"), "a") as f:
        f.write(json.dumps(r) + "\n")
    print(json.dumps(r), flush=True)
    return r


def main(argv):
    tag = argv[0]
    ms, until_y, hold, max_s, scen, base, max_sib, xenv = [], None, 3.0, None, None, False, 1, {}
    i = 1
    while i < len(argv):
        a = argv[i]
        if a == "--until-y":
            until_y = float(argv[i + 1]); i += 2
        elif a == "--hold":
            hold = float(argv[i + 1]); i += 2
        elif a == "--max-s":
            max_s = float(argv[i + 1]); i += 2
        elif a == "--env":
            k, v = argv[i + 1].split("=", 1); xenv[k] = v; i += 2
        elif a == "--base":
            base = True; i += 1
        elif a == "--max-siblings":
            max_sib = int(argv[i + 1]); i += 2
        elif a == "--bin":
            BIN[0] = os.path.abspath(argv[i + 1]); i += 2
        elif a == "--scen":
            scen = argv[i + 1]; i += 2
        else:
            ms.append(int(a)); i += 1
    for m in ms:
        run(tag, m, until_y, hold, max_s, scen, base, max_sib, xenv)


if __name__ == "__main__":
    main(sys.argv[1:])
