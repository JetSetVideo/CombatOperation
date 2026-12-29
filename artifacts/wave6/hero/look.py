#!/usr/bin/env python3
"""HERO wave 6: pictures of the agent before and after, same cameras, one hold of the GPU lock, 4 games side by side.
python3 artifacts/wave6/hero/look.py <job or prefix> ...     DRY=1 lists. Out: ~/.hermes/cache/scratch/w6/hero/look/<job>/
Job names end in _new (target/debug, copied after the lock is taken), _old (the binary frozen before this lane) or _rigid (CO_RIG=rigid)."""
import glob, os, shutil, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
ROOT = os.path.abspath(__file__).split("/artifacts/")[0]
SCR = os.path.expanduser("~/.hermes/cache/scratch/w6/")
OUT, LOCK, W, ME = SCR + "hero/look", SCR + "gpu.lock", SCR + "gpu.wait.", "HERO"
LO, HI = ["--width", "960", "--height", "540"], ["--width", "1600", "--height", "900"]
A = {"CO_W6_ON": "ALL"}
J = {}
for v in ("old", "new", "rigid"):
    E = lambda **k: {**A, **({"CO_RIG": "rigid"} if v == "rigid" else {}), **{a: str(b) for a, b in k.items()}}
    J["views_" + v] = ("hero6_views", 0, E(), LO)
    for m in range(12):
        for n, d in (("f", 150), ("b", 330)):
            J["fit%s%d_%s" % (n, m, v)] = ("hero6_outfit", m, E(CO_MOTION7_CAM="player:%d:2.9:0.95" % d), LO)
    J["roll_" + v] = ("hero6_roll", 0, E(CO_MOTION7_CAM="player:60:4:0.8"), LO)
    J["thrown_" + v] = ("motion6_thrown_me", 0, E(CO_ARMS_TEST_BLAST="3,0,26,0.5", CO_MOTION7_CAM="player:60:5:0.9"), LO)
    J["kill_" + v] = ("arms6_kill", 0, E(CO_W6_BENCH=1, CO_ARMS6_START="35,8,0"), LO)
    J["grab_" + v] = ("arms6_grab", 0, E(CO_W6_BENCH=1, CO_ARMS6_START="35,8,0"), LO)
    J["bomb_" + v] = ("arms6_bomb", 0, E(CO_W6_BENCH=1, CO_ARMS6_START="38,28.75,0", CO_ARMS6_WORK="rope:33,1.2,28;bomb:38,0.7,28"), LO)
    J["boxes_" + v] = ("hero6_views", 0, E(CO_DEBUG_HITBOXES=1), LO)
    J["dead_" + v] = ("hero6_dead", 0, E(CO_ARMS_TEST_BLAST="3,0,23,3", CO_MOTION7_CAM="player:60:4:0.6"), LO)
    J["dog12_" + v] = ("hero6_dog12", 5, E(), HI)
    J["dog12play_" + v] = ("hero6_dog12_play", 5, E(), HI)
    J["dog_m1_" + v] = ("dog6_m1", 1, E(), LO)
    J["dogday_" + v] = ("dog6_day", 0, E(CO_DOG6_PAIR=1, CO_DOG6_ALERT=14.5), LO)
    J["tour_" + v] = ("tour", 0, E(), LO + ["--duration", "3"])
J["dog12_plain"] = ("hero6_dog12", 5, {**A, "CO_BEAST": "0"}, HI)
J["dog12play_plain"] = ("hero6_dog12_play", 5, {**A, "CO_BEAST": "0"}, HI)
J["m7_leaves_on"] = ("mission_7_run", 7, {**A, "CO_AI_PASSIVE": "0"}, LO + ["--duration", "110"])
J["m7_leaves_off"] = ("mission_7_run", 7, {**A, "CO_AI_PASSIVE": "0", "CO_W6_OFF": "S3"}, LO + ["--duration", "110"])
J["tour_none"] = ("tour", 0, {}, LO + ["--duration", "3"])
J["tour_off"] = ("tour", 0, {"CO_W6_OFF": "ALL"}, LO + ["--duration", "3"])
J["tour_a2off"] = ("hero6_views", 0, {"CO_W6_OFF": "A2"}, LO)
want = list(dict.fromkeys(j for a in sys.argv[1:] for j in ([a] if a in J else [k for k in J if k.startswith(a) and (not os.environ.get("V") or k.endswith(os.environ["V"]))])))
if os.environ.get("DRY"): sys.exit("\n".join("%s %s" % (j, J[j]) for j in want))
NEW, OLD = SCR + "hero/bin/new", SCR + "hero/bin/before"

def run(j):
    sc, m, env, extra = J[j]
    out = OUT + "/" + j
    shutil.rmtree(out, ignore_errors=True); os.makedirs(out)
    e = dict(os.environ, **{"CO_AI_PASSIVE": "1", **env})
    with open(out + "/run.log", "w") as log:
        try: subprocess.run([OLD if j.endswith("_old") else NEW, "--scenario", sc, "--mission", str(m), "--shots", out, "--no-hud"] + extra, cwd=ROOT, env=e, stdout=log, stderr=log, timeout=150)
        except subprocess.TimeoutExpired: print(j, "TIMEOUT")
    t = open(out + "/run.log", errors="replace").read()
    print("%-14s png %d SUMMARY %s %s" % (j, len(glob.glob(out + "/*.png")), "SUMMARY" in t, [l[:260] for l in t.splitlines() if "panicked" in l or "NO clear" in l][:2] or ""), flush=True)

open(W + ME, "w").close()
def first():
    f = [(os.path.getmtime(x), x) for x in glob.glob(W + "*") if os.path.exists(x)]
    return min([a for a in f if time.time() - a[0] < 2400] or [(0, W + ME)])[1] == W + ME
while True:
    try:
        if first(): os.mkdir(LOCK); os.remove(W + ME); break
    except FileExistsError: pass
    time.sleep(10)
t0 = time.time(); open(SCR + "gpu.who", "w").write(ME + time.strftime(" %T") + "\n"); print("lock", time.strftime("%T"), len(want), "jobs", flush=True)
try:
    os.makedirs(SCR + "hero/bin", exist_ok=True)
    if os.path.exists(NEW): os.remove(NEW)
    shutil.copy2(os.environ.get("BIN", ROOT + "/target/debug/combat_operation"), NEW)
    def go(j):
        if time.time() - t0 > 270: print(j, "SKIPPED: 5 minutes are up", flush=True)
        else: run(j)
    with ThreadPoolExecutor(int(os.environ.get("PAR", 4))) as ex: list(ex.map(go, want))
finally:
    os.rmdir(LOCK); print("free after %.0f s" % (time.time() - t0))
