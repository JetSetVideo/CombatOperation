#!/usr/bin/env python3
"""VERIFY2 wave-4 pixel probes (numpy). Run: `tools/qa/npy tools/qa/w4px.py <probe> F.png [...] [--region x0,y0,x1,y1] [--horizon y]`

Lengths at native res; regions = fractions if all <= 1 else original pixels. World mask = w3px.world_mask (HUD bands out).
  white  : % px with luma > 240 and > 230 (flash recovery, H6)
  black  : world % luma < 12 / < 20 / < 30, p1 / p50 luma (night black masses, H6)
  sky    : rows above --horizon (fraction, default 0.30): mean luma + high-pass std (luma - 9x9 box mean) and % px
           with |hp| > 6 (paper grain / brush texture, H5)
  tone   : world px split by 31x31-smoothed luma into darker / brighter halves (median split); "tone coverage" =
           share of px at least 25 below their 9x9 local mean (ink dots / hatch strokes) in each half; ratio dark/lit
           (H5 "denser in shadow"); same for the top vs bottom half of the world area (far vs near)
  neon   : in --region: share of px with sat > 0.6, value > 0.85 and hue in 280-340 (magenta) or 160-200 (cyan) (H7 M8)
  gold   : saturated px (s > 0.25, v > 0.12) share with hue 35-60 (gold/amber) and 15-60 (warm) (H6 M9)
  all    : every probe above
"""
import json
import sys

import numpy as np

sys.path.insert(0, __file__.rsplit("/", 1)[0])
import w3px  # noqa: E402


def boxmean(a, r):
    k = 2 * r + 1
    p = np.pad(a, r, mode="edge")
    c = p.cumsum(0).cumsum(1)
    c = np.pad(c, ((1, 0), (1, 0)))
    s = c[k:, k:] - c[:-k, k:] - c[k:, :-k] + c[:-k, :-k]
    return s / (k * k)


def sl(a, region):
    return w3px.region_slice(a, region) if region else a


def white(a, region=None):
    L = w3px.luma(sl(a, region))
    return {"white240_pct": round(float((L > 240).mean() * 100), 2), "white230_pct": round(float((L > 230).mean() * 100), 2),
            "mean_luma": round(float(L.mean()), 1)}


def black(a, region=None):
    L = w3px.luma(a)
    m = w3px.world_mask(*L.shape)
    if region:
        mm = np.zeros_like(m)
        sl(mm, region)[...] = True
        m = mm
    v = L[m]
    return {"blk12_pct": round(float((v < 12).mean() * 100), 2), "blk20_pct": round(float((v < 20).mean() * 100), 2),
            "blk30_pct": round(float((v < 30).mean() * 100), 2), "p1": round(float(np.percentile(v, 1)), 1),
            "p50": round(float(np.median(v)), 1)}


def sky(a, horizon=0.30):
    L = w3px.luma(a)
    h = L.shape[0]
    hp = L - boxmean(L, 4)
    y1 = max(8, int(horizon * h))
    m = w3px.world_mask(*L.shape)[:y1]
    s, hv = L[:y1][m], hp[:y1][m]
    # J21's measure: sd of luma inside 64x64 patches (median over patches fully inside the sky rows + world mask)
    sds = []
    for y in range(0, y1 - 63, 64):
        for x in range(0, L.shape[1] - 63, 64):
            if m[y:y + 64, x:x + 64].all():
                sds.append(float(L[y:y + 64, x:x + 64].std()))
    return {"sky_rows": y1, "sky_mean": round(float(s.mean()), 1), "sky_hp_std": round(float(hv.std()), 2),
            "sky_hp6_pct": round(float((np.abs(hv) > 6).mean() * 100), 2),
            "sky_patch64_sd_med": round(float(np.median(sds)), 2) if sds else None}


def tone(a):
    L = w3px.luma(a)
    m = w3px.world_mask(*L.shape)
    sm = boxmean(L, 15)
    loc = boxmean(L, 4)
    ink = (L < loc - 25)
    med = np.median(sm[m])
    dark, lit = m & (sm < med), m & (sm >= med)
    h = L.shape[0]
    rows = np.arange(h)[:, None] * np.ones((1, L.shape[1]))
    ys = rows[m]
    ymid = np.median(ys)
    top, bot = m & (rows < ymid), m & (rows >= ymid)
    cd, cl = float(ink[dark].mean()), float(ink[lit].mean())
    ct, cb = float(ink[top].mean()), float(ink[bot].mean())
    return {"tone_dark_pct": round(cd * 100, 2), "tone_lit_pct": round(cl * 100, 2),
            "tone_dark_lit": round(cd / cl, 2) if cl > 0 else None,
            "tone_top_pct": round(ct * 100, 2), "tone_bot_pct": round(cb * 100, 2),
            "tone_far_near": round(ct / cb, 2) if cb > 0 else None}


def hsv(a):
    x = a / 255.0
    mx, mn = x.max(-1), x.min(-1)
    d = mx - mn
    s = np.where(mx > 0, d / np.maximum(mx, 1e-6), 0)
    r, g, b = x[..., 0], x[..., 1], x[..., 2]
    hh = np.zeros_like(mx)
    dd = np.maximum(d, 1e-6)
    hh = np.where(mx == r, ((g - b) / dd) % 6, hh)
    hh = np.where(mx == g, (b - r) / dd + 2, hh)
    hh = np.where(mx == b, (r - g) / dd + 4, hh)
    return hh * 60, s, mx


def neon(a, region=None):
    h, s, v = hsv(sl(a, region))
    n = (s > 0.6) & (v > 0.85) & (((h >= 280) & (h <= 340)) | ((h >= 160) & (h <= 200)))
    return {"neon_pct": round(float(n.mean() * 100), 3)}


def gold(a, region=None):
    h, s, v = hsv(sl(a, region))
    m = (s > 0.25) & (v > 0.12)
    if region is None:
        wm = w3px.world_mask(*h.shape)
        m &= wm
    n = max(int(m.sum()), 1)
    return {"sat_px_pct": round(float(m.mean() * 100), 2), "gold35_60_pct": round(float(((h >= 35) & (h <= 60) & m).sum() / n * 100), 2),
            "warm15_60_pct": round(float(((h >= 15) & (h <= 60) & m).sum() / n * 100), 2)}


def boxcon(a, region):
    """H8: |median luma inside the box (central 60 %)| vs the ring around it (box grown by 1x its size)."""
    L = w3px.luma(a)
    h, w = L.shape
    x0, y0, x1, y1 = region
    if max(region) <= 1.0:
        x0, x1, y0, y1 = x0 * w, x1 * w, y0 * h, y1 * h
    bw, bh = x1 - x0, y1 - y0
    ix0, ix1, iy0, iy1 = int(x0 + 0.2 * bw), int(x1 - 0.2 * bw), int(y0 + 0.2 * bh), int(y1 - 0.2 * bh)
    inner = L[max(iy0, 0):max(iy1, iy0 + 1), max(ix0, 0):max(ix1, ix0 + 1)]
    ox0, ox1 = int(max(x0 - bw, 0)), int(min(x1 + bw, w))
    oy0, oy1 = int(max(y0 - bh, 0)), int(min(y1 + bh, h))
    m = np.zeros_like(L, bool)
    m[oy0:oy1, ox0:ox1] = True
    m[int(max(y0, 0)):int(min(y1, h)), int(max(x0, 0)):int(min(x1, w))] = False
    ring = L[m]
    if inner.size == 0 or ring.size == 0:
        return {"box_px": 0}
    return {"box_px": [int(bw), int(bh)], "box_in_med": round(float(np.median(inner)), 1),
            "box_ring_med": round(float(np.median(ring)), 1),
            "box_contrast": round(float(abs(np.median(inner) - np.median(ring))), 1)}


def main(argv):
    probe = argv[0]
    region, horizon, files = None, 0.30, []
    i = 1
    while i < len(argv):
        if argv[i] == "--region":
            region = [float(x) for x in argv[i + 1].split(",")]
            i += 2
        elif argv[i] == "--horizon":
            horizon = float(argv[i + 1])
            i += 2
        else:
            files.append(argv[i])
            i += 1
    for f in files:
        a = w3px.load(f)
        r = {"png": f.rsplit("/", 2)[-2] + "/" + f.rsplit("/", 1)[-1]}
        if probe in ("white", "all"):
            r.update(white(a, region))
        if probe in ("black", "all"):
            r.update(black(a, region))
        if probe in ("sky", "all"):
            r.update(sky(a, horizon))
        if probe in ("tone", "all"):
            r.update(tone(a))
        if probe in ("neon", "all"):
            r.update(neon(a, region))
        if probe in ("gold", "all"):
            r.update(gold(a, region))
        if probe == "box":
            r.update(boxcon(a, region))
        print(json.dumps(r))


if __name__ == "__main__":
    main(sys.argv[1:])
