#!/usr/bin/env python3
"""VERIFY wave-3 pixel probes (numpy). Run through `tools/qa/npy tools/qa/w3px.py ...`.

Every number is computed on the frame's native resolution and every pixel length is reported at
1080p-equivalent (x 1080 / frame height), so 3200x1800 jury frames and 1920x1080 harness frames
(`--width 960 --height 540` on the Retina screen) compare directly.

  w3px.py all   F.png [F2.png ...] [--region x0,y0,x1,y1]   -> one JSON line per frame (every probe)
  w3px.py stats|hue|lines|tone F.png [--region ...]
  w3px.py delta A.png B.png                                 -> share of pixels that changed (G7 intro shots)
Regions: 4 numbers, fractions of the frame if all <= 1, else ORIGINAL pixels.

Probes
- stats: mean / median luma (Rec.709 on sRGB values, 0-255), p99.5, share > 230 (paper white), share < 30,
  share < 12 (crushed void), clip (any channel >= 242).
- hue: pixels with saturation > 0.25 and value > 0.12: circular mean hue (deg), mean saturation, share of
  the saturated pixels in violet 255-300 deg / indigo-blue 215-255 deg / warm 15-60 deg.
- lines (G5): ink = luma < 55 and max channel < 80. Cross-section width of every ink run (horizontal runs on
  near-vertical strokes, vertical runs on near-horizontal ones, run <= 24 px@1080, bounded by pixels at least
  45 luma brighter). Reports p10/p50/p90 width (px@1080), p90/p10 ratio (1 = mechanical uniform line),
  share of cross-sections >= 3 px@1080 ("heavy") and <= 1.5 px@1080 ("hairline").
- tone (G5): 96 px@1080 tiles over the world area; high-passed luma, Hann window, FFT; the dominant peak with
  period 2.5-32 px@1080 and peak/median power >= 30 counts as a periodic (screentone / hatching) tile.
  Reports share of periodic tiles and the median period (px@1080).
- world area (default region for stats/hue/tone): the frame minus the HUD bands (top-left récitatif box
  x<36 % y<34 %, top-right x>80 % y<30 %, bottom 15 %).
"""
import json
import sys

import numpy as np
from PIL import Image


def load(path):
    im = Image.open(path).convert("RGB")
    return np.asarray(im, dtype=np.float32)


def luma(a):
    return 0.2126 * a[..., 0] + 0.7152 * a[..., 1] + 0.0722 * a[..., 2]


def region_slice(a, region):
    h, w = a.shape[:2]
    if region is None:
        return a
    x0, y0, x1, y1 = region
    if max(region) <= 1.0:
        x0, x1, y0, y1 = x0 * w, x1 * w, y0 * h, y1 * h
    return a[int(y0):int(y1), int(x0):int(x1)]


def world_mask(h, w):
    m = np.ones((h, w), bool)
    m[: int(0.34 * h), : int(0.36 * w)] = False
    m[: int(0.30 * h), int(0.80 * w):] = False
    m[int(0.85 * h):, :] = False
    return m


def pick(a, region):
    """Pixels (N,3) of the region, or of the world mask when no region is given."""
    if region is not None:
        r = region_slice(a, region)
        return r.reshape(-1, 3)
    h, w = a.shape[:2]
    return a[world_mask(h, w)]


def stats(a, region=None):
    px = pick(a, region)
    y = luma(px)
    n = max(len(y), 1)
    return {
        "mean_luma": round(float(y.mean()), 1),
        "median_luma": round(float(np.median(y)), 1),
        "p995_luma": round(float(np.percentile(y, 99.5)), 1),
        "pct_gt230": round(100.0 * float((y > 230).sum()) / n, 2),
        "pct_lt30": round(100.0 * float((y < 30).sum()) / n, 2),
        "pct_lt12": round(100.0 * float((y < 12).sum()) / n, 2),
        "pct_clip242": round(100.0 * float((px.max(axis=1) >= 242).sum()) / n, 2),
    }


def hsv(px):
    p = px / 255.0
    mx = p.max(axis=1)
    mn = p.min(axis=1)
    d = mx - mn
    s = np.where(mx > 0, d / np.maximum(mx, 1e-6), 0)
    r, g, b = p[:, 0], p[:, 1], p[:, 2]
    dd = np.maximum(d, 1e-6)
    h = np.where(mx == r, ((g - b) / dd) % 6, np.where(mx == g, (b - r) / dd + 2, (r - g) / dd + 4)) * 60.0
    return h, s, mx


def hue(a, region=None):
    px = pick(a, region)
    h, s, v = hsv(px)
    sel = (s > 0.25) & (v > 0.12)
    n = int(sel.sum())
    if n == 0:
        return {"sat_px_pct": 0.0}
    hh = h[sel]
    ang = np.deg2rad(hh)
    mean = float(np.rad2deg(np.arctan2(np.sin(ang).mean(), np.cos(ang).mean())) % 360)
    return {
        "sat_px_pct": round(100.0 * n / len(px), 1),
        "hue_mean_deg": round(mean, 1),
        "sat_mean": round(float(s[sel].mean()), 3),
        "pct_violet_255_300": round(100.0 * float(((hh >= 255) & (hh < 300)).sum()) / n, 1),
        "pct_indigo_215_255": round(100.0 * float(((hh >= 215) & (hh < 255)).sum()) / n, 1),
        "pct_warm_15_60": round(100.0 * float(((hh >= 15) & (hh < 60)).sum()) / n, 1),
    }


def runs_1d(row):
    """(start, length) of True runs in a 1-D bool array."""
    p = np.concatenate(([0], row.view(np.int8), [0]))
    d = np.diff(p)
    st = np.nonzero(d == 1)[0]
    en = np.nonzero(d == -1)[0]
    return st, en - st


def runlen_map(mask):
    """Per pixel: length of the horizontal True run it belongs to (0 where False)."""
    out = np.zeros(mask.shape, np.int32)
    for y in range(mask.shape[0]):
        st, ln = runs_1d(mask[y])
        for s, l in zip(st, ln):
            out[y, s:s + l] = l
    return out


def cross_sections(y_l, ink, rl_other, maxw, bright_gap):
    """(width, row) of horizontal ink runs whose perpendicular run (rl_other at the run centre) is >= 2x the
    width and that have a much brighter pixel on at least one side."""
    ws = []
    h, w = ink.shape
    for yy in range(h):
        st, ln = runs_1d(ink[yy])
        for s, l in zip(st, ln):
            if l > maxw or s == 0 or s + l >= w:
                continue
            c = s + l // 2
            if rl_other[yy, c] < 2 * l:
                continue
            core = y_l[yy, s:s + l].mean()
            if y_l[yy, s - 1] - core < bright_gap and y_l[yy, s + l] - core < bright_gap:
                continue
            ws.append((l, yy, c))
    return ws


def lines(a, region=None):
    r = region_slice(a, region) if region is not None else a
    h = a.shape[0]
    sc = 1080.0 / h
    y = luma(r)
    ink = (y < 55) & (r.max(axis=2) < 80)
    hh, ww = ink.shape
    if region is None:
        ink &= world_mask(hh, ww)
    maxw = int(round(16 / sc))
    rl_h = runlen_map(ink)
    rl_v = runlen_map(ink.T).T
    w1 = [(l, yy) for (l, yy, c) in cross_sections(y, ink, rl_v, maxw, 45)]
    w2 = [(l, c) for (l, xx, c) in cross_sections(y.T, ink.T, rl_h.T, maxw, 45)]
    arr = np.array(w1 + w2, np.float32)
    if len(arr) < 20:
        return {"lines_n": int(len(arr))}
    ws = arr[:, 0] * sc
    rows = arr[:, 1] / float(hh)
    p10, p50, p90 = (float(np.percentile(ws, q)) for q in (10, 50, 90))
    out = {
        "lines_n": int(len(ws)),
        "line_p10_px": round(p10, 2),
        "line_p50_px": round(p50, 2),
        "line_p90_px": round(p90, 2),
        "line_ratio_p90_p50": round(p90 / max(p50, 1e-3), 2),
        "line_pct_ge2x_median": round(100.0 * float((ws >= 2 * p50).sum()) / len(ws), 1),
        "line_pct_heavy_ge3": round(100.0 * float((ws >= 3.0).sum()) / len(ws), 1),
        "line_pct_hair_le1_5": round(100.0 * float((ws <= 1.5).sum()) / len(ws), 1),
    }
    far = ws[(rows >= 0.20) & (rows < 0.45)]
    near = ws[(rows >= 0.60) & (rows < 0.85)]
    if len(far) >= 20 and len(near) >= 20:
        out.update({"line_mean_far_px": round(float(far.mean()), 2), "line_mean_near_px": round(float(near.mean()), 2),
                    "line_taper_near_far": round(float(near.mean()) / max(float(far.mean()), 1e-3), 2)})
    return out


def box_blur(y, k):
    c = np.cumsum(np.cumsum(np.pad(y, ((k + 1, k), (k + 1, k)), mode="edge"), 0), 1)
    s = c[2 * k + 1:, 2 * k + 1:] - c[:-2 * k - 1, 2 * k + 1:] - c[2 * k + 1:, :-2 * k - 1] + c[:-2 * k - 1, :-2 * k - 1]
    return s / float((2 * k + 1) ** 2)


def tone(a, region=None):
    h0 = a.shape[0]
    sc = 1080.0 / h0
    r = region_slice(a, region) if region is not None else a
    y = luma(r)
    hp = y - box_blur(y, max(2, int(round(8 / sc))))
    t = int(round(96 / sc))
    hh, ww = y.shape
    wm = world_mask(hh, ww) if region is None else np.ones((hh, ww), bool)
    ly, lx = np.mgrid[-t:t, -t:t]
    lr = np.hypot(ly, lx) * sc
    lag_band = (lr >= 2.5) & (lr <= 32) & ((ly > 0) | ((ly == 0) & (lx > 0)))
    hy = np.round(ly / 2.0).astype(int)
    hx = np.round(lx / 2.0).astype(int)
    periods, amps, n_t, n_p = [], [], 0, 0
    for y0 in range(0, hh - t + 1, t):
        for x0 in range(0, ww - t + 1, t):
            if not wm[y0:y0 + t, x0:x0 + t].all():
                continue
            tile = y[y0:y0 + t, x0:x0 + t]
            if tile.std() < 3.0 or (tile < 40).mean() > 0.35:
                continue
            n_t += 1
            # autocorrelation of the high-passed tile: a screen gives a strong secondary peak at the lattice
            # vector with a dip half way (edges / shading decay monotonically from lag 0)
            hpt = hp[y0:y0 + t, x0:x0 + t]
            hpt = hpt - hpt.mean()
            F = np.fft.fft2(hpt, s=(2 * t, 2 * t))
            acf = np.real(np.fft.ifft2(np.abs(F) ** 2))
            acf = np.fft.fftshift(acf) / max(float(acf[0, 0]), 1e-9)
            c = t
            half_acf = acf[c + hy, c + hx]
            score = np.where(lag_band & (acf >= 0.25), acf - half_acf, -9)
            k = np.unravel_index(int(np.argmax(score)), acf.shape)
            peak = float(acf[k])
            dy, dx = k[0] - c, k[1] - c
            if peak >= 0.25 and float(score[k]) >= 0.2:
                n_p += 1
                periods.append(float(np.hypot(dy, dx)) * sc)
                amps.append(float(hpt.std()))
    out = {"tone_tiles": n_t, "tone_pct_periodic": round(100.0 * n_p / max(n_t, 1), 1)}
    if periods:
        p = np.array(periods)
        out.update({"tone_period_p50_px": round(float(np.median(p)), 2),
                    "tone_period_p25_px": round(float(np.percentile(p, 25)), 2),
                    "tone_period_p75_px": round(float(np.percentile(p, 75)), 2),
                    "tone_amp_p50": round(float(np.median(amps)), 1)})
    return out


def delta(pa, pb, thr=40):
    A = np.asarray(Image.open(pa).convert("RGB").resize((480, 270), Image.BILINEAR), np.float32)
    B = np.asarray(Image.open(pb).convert("RGB").resize((480, 270), Image.BILINEAR), np.float32)
    d = np.abs(A - B).max(axis=2)
    # J16's juror metric (scores-J16 l.11): % of pixels whose sum-of-RGB |delta| > 30, at native resolution
    An = np.asarray(Image.open(pa).convert("RGB"), np.int16)
    Bn = np.asarray(Image.open(pb).convert("RGB"), np.int16)
    j16 = float((np.abs(An - Bn).sum(axis=2) > 30).mean()) if An.shape == Bn.shape else float("nan")
    return {"delta_pct_px_changed": round(100.0 * float((d > thr).mean()), 1), "delta_mean_abs": round(float(d.mean()), 1),
            "delta_j16_pct": round(100.0 * j16, 1)}


def parse_region(args):
    if "--region" in args:
        i = args.index("--region")
        reg = [float(v) for v in args[i + 1].split(",")]
        del args[i:i + 2]
        return reg
    return None


def main(argv):
    args = list(argv)
    if not args:
        print(__doc__)
        return 2
    cmd = args.pop(0)
    region = parse_region(args)
    if cmd == "delta":
        print(json.dumps({"a": args[0], "b": args[1], **delta(args[0], args[1])}))
        return 0
    fns = {"stats": [stats], "hue": [hue], "lines": [lines], "tone": [tone], "all": [stats, hue, lines, tone]}[cmd]
    for f in args:
        a = load(f)
        out = {"png": f, "h": a.shape[0], "region": region}
        for fn in fns:
            out.update(fn(a, region))
        print(json.dumps(out), flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
