#!/usr/bin/env python3
"""Nano Banana Pro concept-art runner (wave 5, CHAR5, item F1). Stdlib only.

Model `google/gemini-3-pro-image` via OpenRouter chat completions with modalities [image, text].
Jobs: assets/concept/jobs.json (id, prompt, size, aspect_ratio, target_use). Outputs: assets/concept/<id>.png.
Every call (probe, success, error) is appended to assets/concept/jobs.jsonl.

Safety rails (owner budget $5):
  * default mode = ONE probe call (the first job not yet rendered); nothing else runs.
  * `--all` renders the remaining jobs one by one, NO retries; it stops at the first error.
  * HTTP 402 (no credits) stops immediately with a clear message, exit code 2.
  * hard cap: the summed `usage.cost` of every logged call (all runs, from jobs.jsonl) + the next job's estimate
    must stay <= --cap (default 5.0 USD); a call whose response carries no cost is charged at --est.
  * `--dry-run` prints what would be sent and exits without a network call.

Key: OPENROUTER_API_KEY from the environment or ~/.hermes/.env (never printed).

  python3 tools/art/nanobanana.py            # probe (1 call)
  python3 tools/art/nanobanana.py --all      # render the rest under the cap (owner runs this once credits exist)
  python3 tools/art/nanobanana.py --only robot_goliath,weapon_gl40
"""
import argparse
import base64
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
JOBS = ROOT / "assets/concept/jobs.json"
LOG = ROOT / "assets/concept/jobs.jsonl"
OUT = ROOT / "assets/concept"
URL = "https://openrouter.ai/api/v1/chat/completions"
MODEL = "google/gemini-3-pro-image"


def api_key():
    k = os.environ.get("OPENROUTER_API_KEY", "").strip()
    if k:
        return k
    env = pathlib.Path.home() / ".hermes/.env"
    if env.exists():
        for line in env.read_text().splitlines():
            line = line.strip()
            if line.startswith("OPENROUTER_API_KEY=") and not line.startswith("#"):
                return line.split("=", 1)[1].strip().strip('"').strip("'")
    return ""


def log(rec):
    rec["ts"] = time.strftime("%Y-%m-%dT%H:%M:%S%z")
    with LOG.open("a") as f:
        f.write(json.dumps(rec) + "\n")


def spent():
    total = 0.0
    if LOG.exists():
        for line in LOG.read_text().splitlines():
            try:
                total += float(json.loads(line).get("cost_usd") or 0.0)
            except (ValueError, json.JSONDecodeError):
                continue
    return total


def call(key, job):
    body = {
        "model": job.get("model", MODEL),
        "modalities": ["image", "text"],
        "messages": [{"role": "user", "content": job["prompt"]}],
        "usage": {"include": True},
    }
    if job.get("aspect_ratio"):
        body["image_config"] = {"aspect_ratio": job["aspect_ratio"]}
    req = urllib.request.Request(URL, data=json.dumps(body).encode(), method="POST", headers={
        "Authorization": f"Bearer {key}",
        "Content-Type": "application/json",
        "HTTP-Referer": "https://github.com/combat-operation",
        "X-Title": "Combat Operation concept art",
    })
    try:
        with urllib.request.urlopen(req, timeout=300) as r:
            return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        raw = e.read().decode(errors="replace")
        try:
            return e.code, json.loads(raw)
        except json.JSONDecodeError:
            return e.code, {"raw": raw[:500]}


def save_image(resp, path):
    msg = (resp.get("choices") or [{}])[0].get("message", {})
    for im in msg.get("images") or []:
        url = (im.get("image_url") or {}).get("url", "")
        if url.startswith("data:image"):
            path.write_bytes(base64.b64decode(url.split(",", 1)[1]))
            return True
    return False


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--all", action="store_true", help="render every remaining job (no retries)")
    ap.add_argument("--only", default="", help="comma-separated job ids")
    ap.add_argument("--cap", type=float, default=5.0, help="hard budget cap, USD (all runs)")
    ap.add_argument("--est", type=float, default=None, help="cost estimate per image when the response has none")
    ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args()

    doc = json.loads(JOBS.read_text())
    est = a.est if a.est is not None else float(doc.get("est_cost_per_image_usd", 0.15))
    jobs = doc["jobs"]
    if a.only:
        want = set(a.only.split(","))
        jobs = [j for j in jobs if j["id"] in want]
    todo = [j for j in jobs if not (OUT / f"{j['id']}.png").exists()]
    if not a.all:
        todo = todo[:1]  # probe: exactly one call
    if not todo:
        print("[nanobanana] nothing to do (every selected job has a PNG)")
        return 0
    key = api_key()
    if not key and not a.dry_run:
        print("[nanobanana] OPENROUTER_API_KEY not found (env or ~/.hermes/.env)")
        return 3
    mode = "all" if a.all else "probe"
    for j in todo:
        before = spent()
        if before + est > a.cap:
            print(f"[nanobanana] CAP: spent ${before:.3f} + est ${est:.2f} > cap ${a.cap:.2f}; stopping before {j['id']}")
            return 4
        if a.dry_run:
            print(f"[nanobanana] DRY {j['id']} aspect={j.get('aspect_ratio')} prompt[:120]={j['prompt'][:120]!r}")
            continue
        t0 = time.time()
        status, resp = call(key, j)
        dt = time.time() - t0
        usage = resp.get("usage") or {}
        cost = usage.get("cost")
        out = OUT / f"{j['id']}.png"
        ok = status == 200 and save_image(resp, out)
        charged = float(cost) if cost is not None else (est if status == 200 else 0.0)
        err = resp.get("error") if isinstance(resp.get("error"), dict) else ({"raw": resp.get("raw")} if resp.get("raw") else None)
        log({"mode": mode, "id": j["id"], "model": j.get("model", MODEL), "status": status, "ok": ok,
             "cost_usd": charged, "cost_reported": cost is not None, "usage": usage, "seconds": round(dt, 2),
             "prompt": j["prompt"], "aspect_ratio": j.get("aspect_ratio"), "out": str(out.relative_to(ROOT)) if ok else None,
             "error": err})
        if status == 402:
            msg = (err or {}).get("message", "") if err else ""
            print(f"[nanobanana] HTTP 402 PAYMENT REQUIRED: the OpenRouter account has no credits left ({msg}). "
                  "Add credits at https://openrouter.ai/settings/credits, then rerun. Stopped; no retry.")
            return 2
        if not ok:
            print(f"[nanobanana] FAILED {j['id']} HTTP {status}: {json.dumps(err or resp)[:300]}. Stopped; no retry.")
            return 1
        print(f"[nanobanana] OK {j['id']} -> {out.relative_to(ROOT)} cost ${charged:.4f} (total ${spent():.3f} / cap ${a.cap:.2f}) {dt:.1f}s")
    return 0


if __name__ == "__main__":
    sys.exit(main())
