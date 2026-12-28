#!/usr/bin/env python3
"""GEAR wave 6: every picture of the lane in ONE hold of the GPU lock (5 minutes at most), 4 games side by side.
  BIN=<binary> python3 artifacts/wave6/gear/look.py <job> [<job> ...]     jobs: smoke, or any key of JOBS, or a prefix of one
Out: ~/.hermes/cache/scratch/w6/gear/look/<job>/ (PNG, metrics.jsonl, run.log). The line-up hook brings its own camera."""
import glob, json, os, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
OUT = os.path.expanduser("~/.hermes/cache/scratch/w6/gear/look")
LOCK = os.path.expanduser("~/.hermes/cache/scratch/w6/gpu.lock")
SC = ROOT + "/crates/co_game/scenarios/"
BIN = os.environ.get("BIN", ROOT + "/target/debug/combat_operation")
LO, HI = ["--width", "960", "--height", "540"], []

def scen(name, keys, shots):
    for k in keys: k["god"] = True
    json.dump({"duration": shots[-1] + 0.5, "shot_every": 1000, "shots_at": shots, "keys": keys}, open(SC + name + ".json", "w"), indent=1)

scen("gear6_look", [{"t": 0.0, "label": "look", "slot": 0}], [4.2])
scen("gear6_events", [{"t": 0.0, "label": "events", "slot": 0}], [3.0 + 0.3 * i for i in range(16)])
SPAWN = {0: (0, 22), 1: (0, 80), 2: (0, 74), 3: (0, 78), 7: (0, 80), 8: (0, 50), 9: (0, 58), 11: (0, 58)}
for m, (x, z) in SPAWN.items():
    aim = "point:%.2f,1.40,%.2f" % (x, z - 14)
    views = [None, ([x - 0.75, 1.25, z + 1.25], [x - 0.1, 0.95, z], 34), ([x + 0.95, 1.35, z - 1.0], [x + 0.1, 1.1, z - 0.1], 36), ([x + 1.7, 1.25, z - 0.35], [x + 0.2, 1.05, z - 0.35], 36)]
    scen("gear6_knife_m%d" % m, [dict({"t": 1.6 * i, "label": "view%d" % i, "aim_at": aim, "slot": 1}, **({"cam": {"pos": v[0], "look_at": v[1], "fov": v[2]}} if v else {})) for i, v in enumerate([None] + views)], [2.9, 4.5, 6.1, 7.7])
x, z = SPAWN[0]
scen("gear6_rack", [{"t": 0.0, "label": "rack", "cam": {"pos": [x + 0.15, 1.58, z - 0.16], "look_at": [x + 1.2, 1.58, z - 0.16], "fov": 38}}], [3.5])

E = lambda **k: {a: str(b) for a, b in k.items()}
JOBS = {"tour": ("tour", 0, E(), ["--duration", "3"] + LO), "tour_rows": ("tour", 0, E(CO_W6_ON="E1,E3,E6,H2"), ["--duration", "3"] + LO)}
for m in range(12):
    JOBS["ranks_m%d" % m] = ("gear6_look", m, E(CO_GEAR6_LINEUP=15), LO)
    JOBS["hi_m%d" % m] = ("gear6_look", m, E(CO_GEAR6_LINEUP=15), HI)
    JOBS["blind_m%d" % m] = ("gear6_look", m, E(CO_GEAR6_LINEUP=15, CO_GEAR6_SHUFFLE=os.environ.get("SHUFFLE", 1)), LO)
    JOBS["near_m%d" % m] = ("gear6_look", m, E(CO_GEAR6_LINEUP=15, CO_GEAR6_NEAR=5.5), HI)
for k, on in (("belt", "belt"), ("hand", "hand")):
    for m in SPAWN: JOBS["%s_m%d" % (k, m)] = ("gear6_knife_m%d" % m, m, E(CO_W6_ON="E1", CO_GEAR6_KNIFE=on), HI)
JOBS["rack"] = ("gear6_rack", 0, E(CO_W6_ON="E1", CO_GEAR6_KNIFE="rack"), HI)
ev = lambda m, **k: ("gear6_events", m, E(CO_GEAR6_LINEUP=15, CO_GEAR6_NEAR=6, **k), LO)
JOBS["disarm"] = ev(0, CO_W6_ON="E3", CO_GEAR6_DISARM=3.2)
JOBS["broken"] = ev(0, CO_W6_ON="E3", CO_GEAR6_DISARM="3.2,broken")
JOBS["hat"] = ev(7, CO_W6_ON="H2", CO_GEAR6_GUST="2.2,19")
JOBS["hat"] = JOBS["hat"][:3] + (HI,)
JOBS["tour_off"] = ("tour", 0, E(CO_W6_OFF="ALL"), ["--duration", "3"] + LO)
JOBS["dart"] = ("gear6_events", 0, E(CO_GEAR6_LINEUP=15, CO_GEAR6_NEAR=4, CO_W6_ON="E6", CO_GEAR6_DART=2.5), LO)

PAGES = ["faction_m11", "agent_m11", "faction_m5", "knife_dagger", "knife_utility", "knife_folder", "weapon_dart"]
for c in PAGES: JOBS["codex_" + c] = None

def codex(j):
    out = OUT + "/" + j
    os.makedirs(out, exist_ok=True)
    png = out + "/page.png"
    if os.path.exists(png): os.remove(png)
    e = dict(os.environ, CO_MENU_DRYRUN="1", CO_PROGRESS_DIR=OUT + "/prog", CO_MENU_PAGE="codex:" + j[6:], CO_MENU_SHOT=png)
    with open(out + "/run.log", "w") as log:
        try: subprocess.run([BIN, "--width", "960", "--height", "540"], cwd=ROOT, env=e, stdout=log, stderr=log, timeout=60)
        except subprocess.TimeoutExpired: print(j, "TIMEOUT")
    print("%-10s page %s" % (j, os.path.exists(png)), flush=True)

def run(j):
    if JOBS[j] is None: return codex(j)
    sc, m, env, extra = JOBS[j]
    out = OUT + "/" + j
    os.makedirs(out, exist_ok=True)
    for f in glob.glob(out + "/*"): os.remove(f)
    e = dict(os.environ, CO_AI_PASSIVE="1", **env)
    with open(out + "/run.log", "w") as log:
        try: subprocess.run([BIN, "--scenario", sc, "--mission", str(m), "--shots", out, "--no-hud"] + extra, cwd=ROOT, env=e, stdout=log, stderr=log, timeout=100)
        except subprocess.TimeoutExpired: print(j, "TIMEOUT")
    t = open(out + "/run.log", errors="replace").read()
    bad = [l[:220] for l in t.splitlines() if "panicked" in l or "NO clear" in l]
    print("%-10s png %d SUMMARY %s %s" % (j, len(glob.glob(out + "/*.png")), "SUMMARY" in t, bad or ""), flush=True)

want = [j for a in sys.argv[1:] for j in (["tour", "tour_rows"] if a == "smoke" else [k for k in JOBS if k == a] or [k for k in JOBS if k.startswith(a)])]
# Order of ARMS (board 22:23): wait file, only the oldest one tries; files older than 40 minutes do not count.
W = os.path.dirname(LOCK) + "/gpu.wait."
open(W + "GEAR", "w").close()
def first():
    f = [(os.path.getmtime(x), x) for x in glob.glob(W + "*") if os.path.exists(x)]
    return min([a for a in f if time.time() - a[0] < 2400] or [(0, W + "GEAR")])[1] == W + "GEAR"
while True:
    try:
        if first(): os.mkdir(LOCK); os.remove(W + "GEAR"); break
    except FileExistsError: pass
    time.sleep(20)
t0 = time.time(); print("lock", time.strftime("%T"), len(want), "jobs", flush=True)
def go(j):
    if time.time() - t0 > 240: print(j, "SKIPPED: 5 minutes are up", flush=True)
    else: run(j)
try:
    with ThreadPoolExecutor(4) as p: list(p.map(go, want))
finally:
    os.rmdir(LOCK); print("free", time.strftime("%T"), "held %.0f s" % (time.time() - t0), flush=True)
