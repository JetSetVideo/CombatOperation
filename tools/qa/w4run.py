#!/usr/bin/env python3
"""VERIFY2 wave 4 — run one harness scenario into ~/.hermes/cache/scratch/verify2/<tag> and log it.

  python3 tools/qa/w4run.py --scen qa_w4_reel --mission 7 --tag base/m7 [--env K=V ...] [--extra="--no-hud"]
      [--full] [--bin PATH] [--max-siblings N]

Same as w3run.py (960x540 window = 1920x1080 PNGs on the Retina screen) but logs to artifacts/qa/w4/runs.jsonl.
"""
import argparse
import os
import shlex
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import w3run  # noqa: E402

w3run.SCRATCH = os.path.expanduser("~/.hermes/cache/scratch/verify2")
w3run.RUNS = os.path.join(w3run.ROOT, "artifacts/qa/w4/runs.jsonl")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scen", required=True)
    ap.add_argument("--tag", required=True)
    ap.add_argument("--mission", type=int)
    ap.add_argument("--env", action="append", default=[])
    ap.add_argument("--extra", default="")
    ap.add_argument("--full", action="store_true")
    ap.add_argument("--bin")
    ap.add_argument("--max-siblings", type=int, default=99)
    a = ap.parse_args()
    env = dict(kv.split("=", 1) for kv in a.env)
    rec = w3run.run(a.scen, a.tag, a.mission, env, shlex.split(a.extra), a.full, a.bin, a.max_siblings)
    sys.exit(0 if rec["summary"] else 1)


if __name__ == "__main__":
    main()
