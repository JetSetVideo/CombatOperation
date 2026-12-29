#!/usr/bin/env python3
"""Paint-over runner for wave 7, row I4 (lane VERIFY). Stdlib and macOS `sips` only. Without --go it sends nothing.

  python3 artifacts/wave7/verify/paintover.py                 check the job file and the pictures, print the prompts' heads
  python3 artifacts/wave7/verify/paintover.py --go            ask for the balance, then paint the jobs that have no result yet
  python3 artifacts/wave7/verify/paintover.py --go --only boom,leash

It refuses to start (exit 2) unless the balance is READ and covers every selected job plus 1 USD, which the provider keeps back for
images. If the key may not read its balance, look at https://openrouter.ai/settings/credits and pass --balance <USD>.
No retry: it stops at the first error. Results: painted/<id>.png, log painted/log.jsonl.
"""
import argparse, base64, json, pathlib, subprocess, sys, tempfile, time, urllib.error, urllib.request

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = HERE / "painted"
API = "https://openrouter.ai/api/v1/"
sys.path.insert(0, str(ROOT / "tools/art"))
from nanobanana import api_key, save_image  # noqa: E402  same key lookup and image decoding as wave 5


def check(doc):
    bad, seen = [], set()
    for j in doc["jobs"]:
        for k in ("id", "source", "rows", "lanes", "aspect_ratio", "prompt", "compare"):
            if not j.get(k):
                bad.append(f"{j.get('id')}: no {k}")
        if j["id"] in seen:
            bad.append(f"{j['id']}: twice")
        seen.add(j["id"])
        if not (ROOT / j["source"]).is_file():
            bad.append(f"{j['id']}: missing {j['source']}")
    return bad


def ask(path, key, body=None, wait=60):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(API + path, data=data, headers={"Authorization": f"Bearer {key}", "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=wait) as r:
            return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        return e.code, {"error": e.read().decode(errors="replace")[:300]}
    except (urllib.error.URLError, TimeoutError, ValueError) as e:
        return 0, {"error": str(e)[:300]}


def balance(key):
    """USD left, or None when it cannot be read. None never counts as credit."""
    status, r = ask("credits", key)
    d = r.get("data") or {}
    try:
        return float(d["total_credits"]) - float(d["total_usage"]) if status == 200 else None
    except (KeyError, TypeError, ValueError):
        return None


def small(path, width):
    with tempfile.TemporaryDirectory() as t:
        out = pathlib.Path(t) / "s.png"
        subprocess.run(["sips", "--resampleWidth", str(width), str(path), "--out", str(out)], check=True, capture_output=True)
        return "data:image/png;base64," + base64.b64encode(out.read_bytes()).decode()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--go", action="store_true")
    ap.add_argument("--only", default="")
    ap.add_argument("--balance", type=float, default=None, help="USD you read on the credits page, only if the key cannot read it")
    a = ap.parse_args()
    doc = json.loads((HERE / "paintover.json").read_text())
    bad = check(doc)
    if bad:
        print("job file:", *bad, sep="\n  ")
        return 1
    want = set(filter(None, a.only.split(",")))
    unknown = want - {j["id"] for j in doc["jobs"]}
    if unknown:
        print("no such job:", ", ".join(sorted(unknown)))
        return 1
    todo = [j for j in doc["jobs"] if (not want or j["id"] in want) and not (OUT / f"{j['id']}.png").exists()]
    cost = len(todo) * doc["est_cost_per_image_usd"]
    print(f"{len(doc['jobs'])} jobs are sound, {len(todo)} to paint, about {cost:.2f} USD, cap {doc['cap_usd']:.2f}")
    if not a.go:
        for j in todo:
            print(f"  {j['id']:12} {','.join(j['rows']):28} {j['source']}")
        return 0
    if not todo:
        return 0
    if cost > doc["cap_usd"]:
        print("REFUSED: over the cap. Choose with --only.")
        return 2
    key = api_key()
    if not key:
        print("REFUSED: no OPENROUTER_API_KEY.")
        return 2
    have = balance(key)
    if have is None:
        have = a.balance
    if have is None or not have >= cost + 1.0:
        print(f"REFUSED: balance {'unreadable' if have is None else f'{have:.2f} USD'}, needed {cost + 1.0:.2f} USD. No image was asked for.")
        return 2
    OUT.mkdir(exist_ok=True)
    spent = 0.0
    for j in todo:
        if spent + doc["est_cost_per_image_usd"] > doc["cap_usd"]:
            print("STOP: cap reached")
            return 2
        body = {"model": doc["model"], "modalities": ["image", "text"], "usage": {"include": True}, "image_config": {"aspect_ratio": j["aspect_ratio"]},
                "messages": [{"role": "user", "content": [{"type": "text", "text": j["prompt"]},
                                                           {"type": "image_url", "image_url": {"url": small(ROOT / j["source"], doc["send_width_px"])}}]}]}
        status, r = ask("chat/completions", key, body, 300)
        ok = status == 200 and save_image(r, OUT / f"{j['id']}.png")
        usd = (r.get("usage") or {}).get("cost")
        spent += float(usd) if usd is not None else (doc["est_cost_per_image_usd"] if status == 200 else 0.0)
        with (OUT / "log.jsonl").open("a") as f:
            f.write(json.dumps({"id": j["id"], "status": status, "ok": ok, "usd": usd, "error": r.get("error"), "at": time.strftime("%F %T")}) + "\n")
        print(f"{j['id']}: HTTP {status}, {'painted' if ok else 'FAILED, stopping'}, {spent:.2f} USD so far")
        if not ok:
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
