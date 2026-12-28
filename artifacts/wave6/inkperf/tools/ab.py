#!/usr/bin/env python3
"""INKPERF timing: strict A/B/A(/C/A...) of ink/cel shader variants, env knobs or frozen binaries. No screenshots.

ab.py <batch> <scenario> <mission> <reps> <cfgA> <cfgB>[,<cfgC>...]   (cfgA = baseline)
cfg = name[@ENV=V[@ENV=V..]]  name = a directory var/<name>/ with *.wgsl (missing files = var/orig), or bin:<path>.
Options by env: AB_NIGHT=1, AB_DUR=6, AB_W=1600, AB_AI=1 (bots live). Logs out/<batch>.jsonl.
"""
import json, os, re, shutil, statistics as st, subprocess, sys, time
W = os.path.expanduser("~/.hermes/cache/scratch/w6/inkperf")
SH = W + "/repo/crates/co_game/assets/shaders/render/"
BIN = W + "/target/debug/combat_operation"
DUR = os.environ.get("AB_DUR", "6"); WID = int(os.environ.get("AB_W", "1600"))
LOCK = os.path.expanduser("~/.hermes/cache/scratch/w6/gpu.lock")
FILES = ("ink_post.wgsl", "cel.wgsl", "grade.wgsl", "flash.wgsl")

def sib():
    o = subprocess.run(["ps", "-Ao", "command"], capture_output=True, text=True).stdout
    return sum(1 for l in o.splitlines() if " --scenario " in l and "ab.py" not in l and "caffeinate" not in l and "grep" not in l)

def lock():
    t0 = time.time()
    while True:
        try:
            os.mkdir(LOCK)
            if sib(): os.rmdir(LOCK); time.sleep(20); continue
            open(LOCK + "/../gpu.who", "w").write("inkperf"); return time.time() - t0
        except FileExistsError:
            time.sleep(20)

def unlock():
    try: os.rmdir(LOCK)
    except OSError: pass

def shaders(name):
    for f in FILES:
        v = f"{W}/var/{name}/{f}"
        src = v if os.path.exists(v) else f"{W}/var/orig/{f}"
        shutil.copy(src, SH + f)

def sl():
    r = subprocess.run(["python3", W + "/../sl.py", "now"], capture_output=True, text=True).stdout
    m = re.search(r"p50 ([\d.]+)", r); return float(m.group(1)) if m else -1

def run(cfg, sc, mis):
    parts = cfg.split("@"); name = parts[0]; env = dict(os.environ, CO_NO_MENU="1")
    if not os.environ.get("AB_AI"): env["CO_AI_PASSIVE"] = "1"
    env.update(p.split("=", 1) for p in parts[1:])
    if name.startswith(("new:", "old:")):
        # new:/old: = the patched / unpatched private build with the shaders of var/<x> (missing = that build's own set)
        t = "repo2" if name[0] == "n" else "base"; d = f"{W}/{t}/crates/co_game/assets/shaders/render/"; o = f"{W}/set_{t}"
        for f in os.listdir(o):
            v = f"{W}/var/{name[4:]}/{f}"; shutil.copy(v if os.path.exists(v) else f"{o}/{f}", d + f)
        exe, cwd = f"{W}/{'target2' if t == 'repo2' else 'target_base'}/debug/combat_operation", W
    elif name.startswith("bin:"):
        exe, cwd = name[4:], W
    else:
        shaders(name); exe, cwd = BIN, W + "/repo"
    a = ["caffeinate", "-dims", exe, "--scenario", sc, "--mission", mis, "--no-hud", "--duration", DUR,
         "--width", str(WID), "--height", str(WID * 9 // 16)]
    if os.environ.get("AB_NIGHT"): a.append("--night")
    la = os.getloadavg()[0]; n0 = sib()
    p = subprocess.run(a, cwd=cwd, env=env, capture_output=True, text=True)
    m = re.search(r"\[harness\] SUMMARY (.*)", p.stdout)
    if not m:
        print(cfg, "FAILED", (p.stdout + p.stderr)[-700:]); return None
    s = json.loads(m.group(1)); f = s["frame_time"]
    g = lambda k: (s.get(k) or {}).get("p50", -1)
    return dict(cfg=cfg, sib=n0 + sib(), load=round(la, 1), p50=round(f["ms_p50"], 2), p95=round(f["ms_p95"], 2), n=f["frames"],
                main=g("main_update_us"), acq=g("render_acquire_us"), enc=g("render_encode_present_us"), rcpu=g("render_cpu_us"),
                unf=(s.get("window") or {}).get("unfocused_frames"), occ=(s.get("window") or {}).get("occluded_frames"))

if __name__ == "__main__":
    import signal; signal.signal(signal.SIGTERM, lambda *_: sys.exit(1))
    batch, sc, mis, reps = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
    base, want = sys.argv[5], sys.argv[6].split(",") if len(sys.argv) > 6 else []
    out = open(f"{W}/out/{batch}.jsonl", "a"); waited = lock()
    try:
        hdr = dict(batch=batch, sc=sc, mis=mis, sl=sl(), load=os.getloadavg(), t=time.strftime("%H:%M:%S"), wait=round(waited))
        out.write(json.dumps(hdr) + "\n"); out.flush(); print(f"{batch} {sc} m{mis} {hdr['t']} sl {hdr['sl']} load {hdr['load'][0]:.1f}", flush=True)
        rows = {}; bases = []
        run(base, sc, mis) if os.environ.get("AB_WARM") else None
        prev = run(base, sc, mis); bases.append(prev)
        for r in range(reps):
            for c in (want if r % 2 == 0 else want[::-1]):
                b = run(c, sc, mis); nxt = run(base, sc, mis)
                if prev and b and nxt:
                    d = dict(cfg=c, rep=r, a1=prev, b=b, a2=nxt, d50=round(b["p50"] - (prev["p50"] + nxt["p50"]) / 2, 2),
                             d95=round(b["p95"] - (prev["p95"] + nxt["p95"]) / 2, 2), drift=round(abs(prev["p50"] - nxt["p50"]), 2))
                    out.write(json.dumps(d) + "\n"); out.flush(); rows.setdefault(c, []).append(d); bases.append(nxt)
                    ok = ("ok" if d["drift"] <= 0.35 else "DRIFT") + (" SIBLING" if b["sib"] + nxt["sib"] else "")
                    print(f"  {c[-46:]:46} A {prev['p50']:.2f} B {b['p50']:.2f} A {nxt['p50']:.2f} d50 {d['d50']:+.2f} d95 {d['d95']:+.2f} ld {b['load']} {ok}", flush=True)
                prev = nxt
        bs = [x["p50"] for x in bases if x]
        x = bases[-1] or {}
        print(f"  BASE p50 {min(bs):.2f}..{max(bs):.2f} spread {max(bs)-min(bs):.2f} n{len(bs)} p95 {st.median([q['p95'] for q in bases if q]):.2f} main {x.get('main')} acq {x.get('acq')} enc {x.get('enc')} unf {x.get('unf')} occ {x.get('occ')} | end sl {sl()} load {os.getloadavg()[0]:.1f}")
        for c, d in rows.items():
            print(f"  MED {c[-46:]:46} B {st.median([q['b']['p50'] for q in d]):.2f} d50 {st.median([q['d50'] for q in d]):+.2f} d95 {st.median([q['d95'] for q in d]):+.2f}")
    finally:
        unlock(); shaders("orig")
        for t in ("repo2", "base"):
            for f in os.listdir(f"{W}/set_{t}"): shutil.copy(f"{W}/set_{t}/{f}", f"{W}/{t}/crates/co_game/assets/shaders/render/{f}")
