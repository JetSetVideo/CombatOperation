#!/usr/bin/env python3
"""cost.py OUT BIN SECONDS ROUNDS M:OFF ... : rows on / off alternating (on off off on ..), no pictures, one lock hold per round of one level (< 3 min)."""
import json, os, re, subprocess, sys, time
R = "/Users/macmax/.hermes/cache/scratch/w8/tree"; L = os.path.expanduser("~/.hermes/cache/scratch/w8/gpu.lock")
out, b, sec, n = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
for r in range(n):
    for job in sys.argv[5:]:
        m, off = job.split(":")
        while True:
            try: os.mkdir(L); break
            except FileExistsError: time.sleep(2)
        try:
            for o in (["", off, off, ""] if r % 2 == 0 else [off, "", "", off]):
                e = dict(os.environ, CO_AI_PASSIVE="1", CO_W8_OFF=o, CO_NO_MENU="1")
                load = os.getloadavg()[0]
                p = subprocess.run(["caffeinate", "-dims", b, "--scenario", "sets82_cost_m" + m, "--mission", m, "--duration", sec, "--width", "1600", "--height", "900"], cwd=R, env=e, capture_output=True, text=True, errors="replace")
                g = re.search(r"\[harness\] SUMMARY (.*)", p.stdout + p.stderr)
                if not g: print("no summary", m, o); continue
                s = json.loads(g[1]); f = s["frame_time"]; c = s.get("counters_us", {})
                d = dict(m=int(m), off=o, p50=round(f["ms_p50"], 2), p95=round(f["ms_p95"], 2), cpu=s["main_update_us"]["p50"], rcpu=s["render_cpu_us"]["p50"], acq=s["render_acquire_us"]["p50"], water=(c.get("water_us") or {}).get("p50"), load=round(load, 1), valid=s["contention"]["valid_perf"])
                open(out, "a").write(json.dumps(d) + "\n"); print(d, flush=True)
        finally: os.rmdir(L)
        time.sleep(5)
