#!/usr/bin/env python3
"""Camera counts of wave 8 (C1). Runs missions with a per-frame log and counts lens-in-geometry, hidden agent and jumps.
  cam8.py run <tag> <missions, e.g. 1,5,8> [KEY=VALUE ..]   (one window-lock hold of at most 175 s per mission)
  CAM8_SHOTS=1 adds a picture per second (200 MB a mission: delete them after `worst`). CAM8_SECS shortens a run.
  cam8.py sum <tag> [<tag2> ..]     table
  cam8.py worst <tag> [n]           the worst places, with the nearest picture
"""
import json, math, os, shutil, subprocess, sys, time
from pathlib import Path
R = Path(__file__).resolve().parents[2]
S = Path.home() / ".hermes/cache/scratch/w8/cam"
LOCK = Path.home() / ".hermes/cache/scratch/w8/gpu.lock"
SECS = int(os.environ.get("CAM8_SECS", 165))


def scenario(m):
    d = json.load(open(R / f"crates/co_game/scenarios/mission_{m}_run.json"))
    d.update(duration=SECS, shot_every=1.0, god=True)
    d.pop("shots_at", None)
    (R / f"crates/co_game/scenarios/cam8_m{m}.json").write_text(json.dumps(d))


def run(tag, missions, env):
    bin_ = S / "bin" / tag / "combat_operation"
    bin_.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["cp", "-c", str(R / "target/debug/combat_operation"), str(bin_)], check=True)  # APFS clone: no disk space
    for m in missions:
        scenario(m)
        out = S / tag / f"m{m}"
        shutil.rmtree(out, ignore_errors=True)
        out.mkdir(parents=True)
        while True:
            try:
                LOCK.mkdir()
                break
            except FileExistsError:
                time.sleep(5)
        try:
            e = dict(os.environ, CO_CAM8_LOG=str(out / "frames.jsonl"), CO_AI_PASSIVE="1", **env)
            with open(out / "run.log", "w") as f:
                try:
                    rc = subprocess.run([str(bin_), "--scenario", f"cam8_m{m}", *(["--shots", str(out / "shots")] if os.environ.get("CAM8_SHOTS") else []), "--width", "960", "--height", "540"], cwd=R, env=e, stdout=f, stderr=f, timeout=178).returncode
                except subprocess.TimeoutExpired:
                    rc = "stopped at 178 s"
        finally:
            LOCK.rmdir()
        ok = "SUMMARY" in (out / "run.log").read_text(errors="replace")
        print(f"m{m} rc {rc} summary {ok} frames {len(load(tag, m))}", flush=True)
    shutil.rmtree(bin_.parent)


def load(tag, m):
    f = S / tag / f"m{m}" / "frames.jsonl"
    if not f.exists():
        return []
    rows = []
    for line in f.read_text().splitlines():
        try:
            rows.append(json.loads(line))
        except ValueError:
            pass  # last line of a stopped run
    # the camera's OWN jump: its place in his view (turned back by his yaw), so that a fast turn of his is no jump
    def own(r):
        x, y, z = (a - b for a, b in zip(r["cam"], r["me"]))
        s, c = math.sin(r["yaw"]), math.cos(r["yaw"])
        return (c * x - s * z, y, s * x + c * z)
    last = None
    for r in rows:
        o = own(r)
        # .. and the lens itself moved: he snaps up a stair step of 0.5 m while the lens glides on
        r["own"] = min(math.dist(o, last[0]), math.dist(r["cam"], last[1])) if last else 0.0
        last = (o, r["cam"])
    return rows


def lost(r):
    """He cannot be seen: something solid that is no outline before two of three points, faded away by the camera, or out of the frame."""
    return r["hid"] >= 2 or r["fade"] > 0.45 or r.get("off", False)


TESTS = {
    "in solid": lambda r: r["solid"], "in leaf": lambda r: r["leaf"], "in prop": lambda r: r["prop"], "under ground": lambda r: r["under"],
    "outlined": lambda r: r.get("lined", 0) >= 2, "solid before him": lambda r: r["hid"] >= 2, "prop before him": lambda r: r["hid"] + r["hidp"] >= 2 and r["hid"] < 2,
    "out of frame": lambda r: r.get("off", False), "faded": lambda r: r["fade"] > 0.45, "LOST": lost, "jump > 0.4": lambda r: r["jump"] > 0.4, "own jump": lambda r: r["own"] > 0.4, "own, dt<25ms": lambda r: r["own"] > 0.4 and r["dt"] < 0.025,
}


def table(tags):
    print(f"{'':18}" + "".join(f"{k[:12]:>13}" for k in ["frames", "p50 ms", *TESTS, "arm m p50", "pumped m/min"]))
    for t in tags:
        for d in sorted((S / t).glob("m*")):
            rows = load(t, d.name[1:])
            if not rows:
                continue
            dt = sorted(r["dt"] for r in rows)
            mins = sum(dt) / 60
            pump = sum(abs(a["dist"] - b["dist"]) for a, b in zip(rows, rows[1:])) / mins
            v = [len(rows), f"{dt[len(dt) // 2] * 1000:.1f}", *[sum(map(f, rows)) for f in TESTS.values()], f"{sorted(r['dist'] for r in rows)[len(rows) // 2]:.2f}", f"{pump:.0f}"]
            print(f"{t + ' ' + d.name:18}" + "".join(f"{x:>13}" for x in v))


def worst(tag, n):
    spots = []
    for d in sorted((S / tag).glob("m*")):
        rows = load(tag, d.name[1:])
        run_, prev = [], None
        for i, r in enumerate(rows):
            bad = [k for k in ("in solid", "in leaf", "in prop", "under ground", "LOST", "own jump") if TESTS[k](r)] or (["prop before him"] if TESTS["prop before him"](r) else [])
            if bad and run_ and i - run_[-1][0] < 30:
                run_.append((i, r, bad))
            elif bad:
                if run_:
                    spots.append((d.name, run_))
                run_ = [(i, r, bad)]
        if run_:
            spots.append((d.name, run_))
    spots.sort(key=lambda s: -len(s[1]))
    for m, s in spots[:n]:
        kinds = {}
        for _, r, b in s:
            for k in b:
                kinds[k] = kinds.get(k, 0) + 1
        mid = s[len(s) // 2][1]
        f = S / tag / m / "shots/metrics.jsonl"
        shots = [json.loads(x) for x in f.read_text().splitlines()] if f.exists() else []
        def off(x):
            c = x.get("counters", x)
            p = [c.get(f"camera_pos_{a}", 1e9) for a in "xyz"]
            return min(sum((a - b) ** 2 for a, b in zip(p, r["cam"])) for _, r, _ in s) ** 0.5
        best = min(range(len(shots)), key=lambda i: off(shots[i]), default=-1)
        png = sorted((S / tag / m / "shots").glob("*.png"))
        print(m, "agent", mid["me"], "frames", len(s), kinds, "by", {r["who"] for _, r, _ in s if r["who"]}, "| picture", png[best].name if 0 <= best < len(png) else "none")


a = sys.argv[1:]
if a[:1] == ["run"]:
    run(a[1], a[2].split(","), dict(x.split("=", 1) for x in a[3:]))
    table([a[1]])
elif a[:1] == ["sum"]:
    table(a[1:])
elif a[:1] == ["worst"]:
    worst(a[1], int(a[2]) if len(a) > 2 else 5)
else:
    print(__doc__)
