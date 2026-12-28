#!/usr/bin/env python3
"""VERIFY3 wave 5 — telemetry reader for harness run dirs (metrics.jsonl = one row per shot, summary.json).

  python3 tools/qa/w5tel.py rows <dir> <prefix>[,<prefix>...]      per-shot table of counters matching the prefixes
  python3 tools/qa/w5tel.py range <dir> <prefix>[,...]             min / max / first-change shot / final per key
  python3 tools/qa/w5tel.py newkeys <base_dir> <dir>               counters present in <dir> but not <base_dir> (new telemetry)
  python3 tools/qa/w5tel.py us <base_dir> <dir>                    counters_us p50/p95 side by side (+ new systems)
  python3 tools/qa/w5tel.py fresh <dir> <src>[,<src>...]           is the run (metrics.jsonl mtime) newer than each source file?
Prints only compact lines (never dump a harness log). Stdlib only.
"""
import json
import os
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def rows(d):
    out = []
    p = os.path.join(d, "metrics.jsonl")
    for line in open(p, errors="replace"):
        try:
            out.append(json.loads(line))
        except ValueError:
            pass
    return out


def flat(r):
    c = dict(r.get("counters", {}))
    pl = r.get("player") or {}
    if isinstance(pl, dict):
        for k, v in pl.items():
            if isinstance(v, (int, float)):
                c["player." + k] = v
            elif isinstance(v, list) and v and all(isinstance(x, (int, float)) for x in v):
                c["player." + k] = v
    return c


def match(k, prefs):
    return any(k.startswith(p) for p in prefs)


def summary(d):
    p = os.path.join(d, "summary.json")
    return json.load(open(p)) if os.path.exists(p) else {}


def main(a):
    cmd = a[0]
    if cmd == "rows":
        prefs = a[2].split(",")
        rs = rows(a[1])
        keys = sorted({k for r in rs for k in flat(r) if match(k, prefs)})
        print("shot t label | " + " ".join(keys))
        for r in rs:
            f = flat(r)
            vals = []
            for k in keys:
                v = f.get(k)
                vals.append("-" if v is None else (f"{v:.3g}" if isinstance(v, (int, float)) else str(v)))
            print(f"{r.get('shot')} {r.get('t', 0):.1f} {str(r.get('label', ''))[:28]!r} | " + " ".join(vals))
    elif cmd == "range":
        prefs = a[2].split(",")
        rs = rows(a[1])
        keys = sorted({k for r in rs for k in flat(r) if match(k, prefs)})
        for k in keys:
            vs = [flat(r).get(k) for r in rs]
            nums = [v for v in vs if isinstance(v, (int, float))]
            if not nums:
                continue
            first = next((i for i in range(1, len(vs)) if vs[i] != vs[0]), None)
            print(f"{k}: min {min(nums):.4g} max {max(nums):.4g} first_change_shot {first} final {nums[-1]:.4g}")
    elif cmd == "newkeys":
        b = set(summary(a[1]).get("counters_final", {}) or {})
        n = summary(a[2]).get("counters_final", {}) or {}
        for k in sorted(set(n) - b):
            print(k, n[k])
    elif cmd == "us":
        b = summary(a[1]).get("counters_us", {})
        n = summary(a[2]).get("counters_us", {})
        for k in sorted(set(b) | set(n)):
            bb, nn = b.get(k, {}), n.get(k, {})
            print(f"{k:32s} base p50 {bb.get('p50', '-')!s:>8} p95 {bb.get('p95', '-')!s:>8} | now p50 {nn.get('p50', '-')!s:>8} p95 {nn.get('p95', '-')!s:>8}")
    elif cmd == "fresh":
        m = os.path.getmtime(os.path.join(a[1], "metrics.jsonl"))
        print("run", time.strftime("%H:%M:%S", time.localtime(m)))
        for s in a[2].split(","):
            p = s if os.path.isabs(s) else os.path.join(ROOT, s)
            sm = os.path.getmtime(p)
            print(f"  {'OK   ' if m > sm else 'STALE'} {s} {time.strftime('%H:%M:%S', time.localtime(sm))}")
    else:
        print(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:] or ["help"])
