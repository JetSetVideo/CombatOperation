#!/usr/bin/env python3
"""BODY2 wave 6: pictures in one hold of the GPU lock, 4 games side by side.  python3 artifacts/wave6/body2/look.py <job or prefix> ...
Out: ~/.hermes/cache/scratch/w6/body2/look/<job>/ (PNG, metrics.jsonl, run.log). DRY=1 lists the jobs. The binary is copied after the lock is taken."""
import glob, os, shutil, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
ROOT = os.path.abspath(__file__).split("/artifacts/")[0]
SCR = os.path.expanduser("~/.hermes/cache/scratch/w6/")
OUT, LOCK, W = SCR + "body2/look", SCR + "gpu.lock", SCR + "gpu.wait."
LO, HI = ["--width", "960", "--height", "540"], ["--width", "1600", "--height", "900"]
E = lambda **k: {a: str(b) for a, b in k.items()}
J = {"tour": ("tour", 0, E(), ["--duration", "3"] + LO), "tour_all": ("tour", 0, E(CO_W6_ON="ALL"), ["--duration", "3"] + LO), "tour_off": ("tour", 0, E(CO_W6_OFF="ALL"), ["--duration", "3"] + LO), "tour_rigid": ("tour", 0, E(CO_RIG="rigid"), ["--duration", "3"] + LO)}
for r in ("skin", "rigid"):
    J["stand_" + r] = ("body6_lineup", 0, E(CO_BODY6_LINEUP=1, CO_RIG=r), LO)
    for a in ("walk", "run", "aim", "crouch", "prone"):
        J[a + "_" + r] = ("body6_moves", 0, E(CO_BODY6_LINEUP=a, CO_RIG=r), LO)
    for a in ("dead", "thrown"):
        J[a + "_" + r] = ("body6_thrown", 0, E(CO_BODY6_LINEUP=a, CO_RIG=r), LO)
    J["night_" + r] = ("body6_moves", 1, E(CO_BODY6_LINEUP="walk", CO_RIG=r), LO)
    J["boxes_" + r] = ("body6_lineup", 0, E(CO_BODY6_LINEUP=1, CO_RIG=r, CO_DEBUG_HITBOXES=1), LO)
    J["cost_" + r] = ("body6_cost", 5, E(CO_RIG=r), LO)
for m in (0, 5, 7): J["guns_m%d" % m] = ("gear6_look", m, E(CO_GEAR6_LINEUP=15, CO_GEAR6_NEAR=4, CO_W6_ON="A1"), HI)
exec(open(os.path.dirname(os.path.abspath(__file__)) + "/more_jobs.py").read()) if os.path.exists(os.path.dirname(os.path.abspath(__file__)) + "/more_jobs.py") else None
want = list(dict.fromkeys(j for a in sys.argv[1:] for j in ([a] if a in J else [k for k in J if k.startswith(a)])))
if os.environ.get("DRY"): sys.exit("\n".join("%s %s" % (j, J[j]) for j in want))
BIN = SCR + "body2/bin/combat_operation"

def run(j):
    sc, m, env, extra = J[j]
    out = OUT + "/" + j
    shutil.rmtree(out, ignore_errors=True); os.makedirs(out)
    e = dict(os.environ, **{"CO_AI_PASSIVE": "1", **env})
    with open(out + "/run.log", "w") as log:
        try: subprocess.run([BIN, "--scenario", sc, "--mission", str(m), "--shots", out, "--no-hud"] + extra, cwd=ROOT, env=e, stdout=log, stderr=log, timeout=120)
        except subprocess.TimeoutExpired: print(j, "TIMEOUT")
    t = open(out + "/run.log", errors="replace").read()
    print("%-14s png %d SUMMARY %s %s" % (j, len(glob.glob(out + "/*.png")), "SUMMARY" in t, [l[:260] for l in t.splitlines() if "panicked" in l or "NO clear" in l][:2] or ""), flush=True)

open(W + "BODY2", "w").close()
def first():
    f = [(os.path.getmtime(x), x) for x in glob.glob(W + "*") if os.path.exists(x)]
    return min([a for a in f if time.time() - a[0] < 2400] or [(0, W + "BODY2")])[1] == W + "BODY2"
while True:
    try:
        if first(): os.mkdir(LOCK); os.remove(W + "BODY2"); break
    except FileExistsError: pass
    time.sleep(20)
t0 = time.time(); open(SCR + "gpu.who", "w").write("BODY2\n"); print("lock", time.strftime("%T"), len(want), "jobs", flush=True)
try:
    os.makedirs(SCR + "body2/bin", exist_ok=True)
    if os.path.exists(BIN): os.remove(BIN)
    shutil.copy2(os.environ.get("BIN", ROOT + "/target/debug/combat_operation"), BIN)
    def go(j):
        if time.time() - t0 > 270: print(j, "SKIPPED: 5 minutes are up", flush=True)
        else: run(j)
    with ThreadPoolExecutor(int(os.environ.get("PAR", 4))) as ex: list(ex.map(go, want))
finally:
    os.rmdir(LOCK); print("free after %.0f s" % (time.time() - t0))
