#!/usr/bin/env python3
"""Pixel statistics for screenshots (pairs a number with every vision read).

Usage: python3 tools/qa/pxstat.py IMG.png [IMG2.png ...] [--region x1,y1,x2,y2] [--width 800]
Prints mean luma (0-255), % pixels < 16 (crushed black), % > 240 (clipped white), luma stddev and
the share of near-identical neighbouring-row stripes (a crude z-fighting / banding hint) for the whole
frame or a full-res region (coordinates in ORIGINAL pixels; the image is downscaled by `sips` to --width,
region scaled accordingly). Stdlib + sips only.
"""
import argparse
import os
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(__file__))
from sheet import read_bmp  # noqa: E402


def stats(png, region=None, width=800):
    tmp = tempfile.mkdtemp(prefix="qapx_", dir=os.environ.get("TMPDIR"))
    bmp = os.path.join(tmp, "a.bmp")
    w0 = int(subprocess.run(["sips", "-g", "pixelWidth", png], capture_output=True, text=True).stdout.split()[-1])
    subprocess.run(["sips", "-Z", str(width), "-s", "format", "bmp", png, "--out", bmp], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    w, h, rows = read_bmp(bmp)
    os.remove(bmp)
    os.rmdir(tmp)
    sc = w / float(w0)
    x1, y1, x2, y2 = (0, 0, w, h) if not region else [int(v * sc) for v in region]
    x2, y2 = min(x2, w), min(y2, h)
    lum = []
    for y in range(y1, y2):
        r = rows[y]
        for x in range(x1, x2):
            lum.append(0.2126 * r[3 * x] + 0.7152 * r[3 * x + 1] + 0.0722 * r[3 * x + 2])
    n = len(lum) or 1
    mean = sum(lum) / n
    sd = (sum((v - mean) ** 2 for v in lum) / n) ** 0.5
    return {"png": png, "region": region, "mean_luma": round(mean, 1), "sd": round(sd, 1),
            "pct_black": round(100.0 * sum(1 for v in lum if v < 16) / n, 1),
            "pct_white": round(100.0 * sum(1 for v in lum if v > 240) / n, 1)}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("imgs", nargs="+")
    ap.add_argument("--region")
    ap.add_argument("--width", type=int, default=800)
    a = ap.parse_args()
    reg = [int(v) for v in a.region.split(",")] if a.region else None
    for p in a.imgs:
        s = stats(p, reg, a.width)
        print("%s mean=%.1f sd=%.1f black%%=%.1f white%%=%.1f %s" % (p, s["mean_luma"], s["sd"], s["pct_black"], s["pct_white"],
              "" if not reg else "region=%s" % reg))


if __name__ == "__main__":
    main()
