#!/usr/bin/env python3
"""VERIFY3 wave 5 — pixel instruments (numpy + pillow via tools/qa/npy).

  tools/qa/npy tools/qa/w5px.py rgb <png> x1,y1,x2,y2 [x1,y1,x2,y2 ...]   mean RGB + median + luma per region, then the
                                                                           pairwise mean-RGB distance matrix (A2 card states)
  tools/qa/npy tools/qa/w5px.py delta <a.png> <b.png> [x1,y1,x2,y2]       % px with sum|dRGB| > 30 (J16 metric) + mean luma a/b
  tools/qa/npy tools/qa/w5px.py hue <png> x1,y1,x2,y2                      share of red/orange (glow), warm, saturated px
  tools/qa/npy tools/qa/w5px.py grid <png> [cols] [rows]                   mean RGB per grid cell (find cards/panels fast)
Regions are in ORIGINAL pixels (1920x1080 for --width 960 runs on Retina).
"""
import sys

import numpy as np
from PIL import Image


def load(p):
    return np.asarray(Image.open(p).convert("RGB")).astype(np.float32)


def reg(a, r):
    if not r:
        return a
    x1, y1, x2, y2 = [int(v) for v in r.split(",")]
    return a[y1:y2, x1:x2]


def luma(a):
    return 0.2126 * a[..., 0] + 0.7152 * a[..., 1] + 0.0722 * a[..., 2]


def main(av):
    cmd = av[0]
    if cmd == "rgb":
        a = load(av[1])
        means = []
        for r in av[2:]:
            b = reg(a, r)
            m = b.reshape(-1, 3).mean(0)
            med = np.median(b.reshape(-1, 3), 0)
            means.append(m)
            print(f"{r}: mean {m.round(1).tolist()} median {med.round(0).tolist()} luma {luma(b).mean():.1f}")
        if len(means) > 1:
            print("pairwise mean-RGB distance:")
            for i, mi in enumerate(means):
                print("  " + " ".join(f"{np.linalg.norm(mi - mj):6.1f}" for mj in means))
    elif cmd == "delta":
        a, b = load(av[1]), load(av[2])
        r = av[3] if len(av) > 3 else None
        a, b = reg(a, r), reg(b, r)
        d = np.abs(a - b).sum(-1)
        print(f"changed_pct {100 * (d > 30).mean():.2f} mean_luma_a {luma(a).mean():.1f} mean_luma_b {luma(b).mean():.1f}")
    elif cmd == "hue":
        b = reg(load(av[1]), av[2])
        r, g, bl = b[..., 0], b[..., 1], b[..., 2]
        mx, mn = b.max(-1), b.min(-1)
        sat = (mx - mn) / np.maximum(mx, 1)
        redor = (r > 150) & (r > g * 1.4) & (r > bl * 1.8) & (sat > 0.4)
        warm = (r > bl * 1.3) & (sat > 0.25)
        print(f"red_orange_pct {100 * redor.mean():.2f} warm_pct {100 * warm.mean():.2f} saturated_pct {100 * (sat > 0.5).mean():.2f} "
              f"luma {luma(b).mean():.1f}")
    elif cmd == "grid":
        a = load(av[1])
        cols = int(av[2]) if len(av) > 2 else 8
        rows = int(av[3]) if len(av) > 3 else 6
        h, w = a.shape[:2]
        for j in range(rows):
            cells = []
            for i in range(cols):
                c = a[j * h // rows:(j + 1) * h // rows, i * w // cols:(i + 1) * w // cols].reshape(-1, 3).mean(0)
                cells.append("%3d,%3d,%3d" % tuple(c))
            print(f"row{j}: " + " | ".join(cells))
    else:
        print(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:] or ["help"])
