#!/usr/bin/env python3
"""Contact sheet: N screenshots -> one labelled grid PNG (stdlib + macOS `sips`).

Usage:
  python3 tools/qa/sheet.py OUT.png IMG1.png IMG2.png ... [--cols 4] [--width 640] [--title "text"]
  python3 tools/qa/sheet.py OUT.png --dir artifacts/shots/w1b-qa/run1 [--cols 4]
Labels under each tile: file name + (if metrics.jsonl is next to the png) t, label, window p50/max ms.
How: `sips -Z <width> -s format bmp` per image into a temp dir, parse the 24/32-bit BMP, paste into a
canvas, draw labels with a built-in 5x7 bitmap font, write PNG with zlib (no PIL needed).
"""
import argparse
import glob
import json
import os
import struct
import subprocess
import sys
import tempfile
import zlib

FONT = {  # 5x7, rows top->bottom, 5 bits each
    'A': "01110 10001 10001 11111 10001 10001 10001", 'B': "11110 10001 11110 10001 10001 10001 11110",
    'C': "01111 10000 10000 10000 10000 10000 01111", 'D': "11110 10001 10001 10001 10001 10001 11110",
    'E': "11111 10000 11110 10000 10000 10000 11111", 'F': "11111 10000 11110 10000 10000 10000 10000",
    'G': "01111 10000 10000 10011 10001 10001 01111", 'H': "10001 10001 11111 10001 10001 10001 10001",
    'I': "01110 00100 00100 00100 00100 00100 01110", 'J': "00111 00010 00010 00010 00010 10010 01100",
    'K': "10001 10010 11100 10100 10010 10001 10001", 'L': "10000 10000 10000 10000 10000 10000 11111",
    'M': "10001 11011 10101 10101 10001 10001 10001", 'N': "10001 11001 10101 10011 10001 10001 10001",
    'O': "01110 10001 10001 10001 10001 10001 01110", 'P': "11110 10001 10001 11110 10000 10000 10000",
    'Q': "01110 10001 10001 10001 10101 10010 01101", 'R': "11110 10001 10001 11110 10100 10010 10001",
    'S': "01111 10000 01110 00001 00001 00001 11110", 'T': "11111 00100 00100 00100 00100 00100 00100",
    'U': "10001 10001 10001 10001 10001 10001 01110", 'V': "10001 10001 10001 10001 10001 01010 00100",
    'W': "10001 10001 10001 10101 10101 11011 10001", 'X': "10001 01010 00100 00100 00100 01010 10001",
    'Y': "10001 01010 00100 00100 00100 00100 00100", 'Z': "11111 00010 00100 01000 10000 10000 11111",
    '0': "01110 10011 10101 10101 11001 10001 01110", '1': "00100 01100 00100 00100 00100 00100 01110",
    '2': "01110 10001 00001 00110 01000 10000 11111", '3': "11110 00001 01110 00001 00001 00001 11110",
    '4': "00010 00110 01010 10010 11111 00010 00010", '5': "11111 10000 11110 00001 00001 10001 01110",
    '6': "01110 10000 11110 10001 10001 10001 01110", '7': "11111 00001 00010 00100 01000 01000 01000",
    '8': "01110 10001 01110 10001 10001 10001 01110", '9': "01110 10001 10001 01111 00001 00001 01110",
    '.': "00000 00000 00000 00000 00000 01100 01100", ',': "00000 00000 00000 00000 01100 00100 01000",
    ':': "00000 01100 01100 00000 01100 01100 00000", '-': "00000 00000 00000 11111 00000 00000 00000",
    '_': "00000 00000 00000 00000 00000 00000 11111", '/': "00001 00010 00010 00100 01000 01000 10000",
    '(': "00010 00100 01000 01000 01000 00100 00010", ')': "01000 00100 00010 00010 00010 00100 01000",
    '=': "00000 00000 11111 00000 11111 00000 00000", '+': "00000 00100 00100 11111 00100 00100 00000",
    '%': "11001 11010 00010 00100 01000 01011 10011", '>': "01000 00100 00010 00001 00010 00100 01000",
    '<': "00010 00100 01000 10000 01000 00100 00010", '#': "01010 11111 01010 01010 11111 01010 00000",
    '[': "01110 01000 01000 01000 01000 01000 01110", ']': "01110 00010 00010 00010 00010 00010 01110",
    "'": "00100 00100 00000 00000 00000 00000 00000", '|': "00100 00100 00100 00100 00100 00100 00100",
    ' ': "00000 00000 00000 00000 00000 00000 00000", '?': "01110 10001 00010 00100 00100 00000 00100",
}


def read_bmp(path):
    b = open(path, "rb").read()
    off = struct.unpack_from("<I", b, 10)[0]
    w, h = struct.unpack_from("<ii", b, 18)
    bpp = struct.unpack_from("<H", b, 28)[0]
    comp = struct.unpack_from("<I", b, 30)[0]
    if bpp not in (24, 32):
        raise ValueError("bmp bpp %d" % bpp)
    bottom_up = h > 0
    h = abs(h)
    stride = ((w * bpp // 8) + 3) & ~3
    px = bpp // 8
    rows = []
    for y in range(h):
        sy = (h - 1 - y) if bottom_up else y
        row = b[off + sy * stride: off + sy * stride + w * px]
        # BGR(A) -> RGB
        out = bytearray(w * 3)
        out[0::3] = row[2::px]
        out[1::3] = row[1::px]
        out[2::3] = row[0::px]
        rows.append(out)
    _ = comp
    return w, h, rows


def write_png(path, w, h, rows):
    raw = b"".join(b"\x00" + bytes(r) for r in rows)

    def chunk(t, d):
        c = struct.pack(">I", len(d)) + t + d
        return c + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(png)


def draw_text(canvas, x0, y0, text, scale=2, color=(255, 255, 255), maxw=None):
    x = x0
    for ch in text.upper():
        g = FONT.get(ch, FONT['?'])
        if maxw is not None and x + 6 * scale > x0 + maxw:
            break
        for ry, bits in enumerate(g.split()):
            for rx, bit in enumerate(bits):
                if bit == "1":
                    for dy in range(scale):
                        yy = y0 + ry * scale + dy
                        if 0 <= yy < len(canvas):
                            row = canvas[yy]
                            for dx in range(scale):
                                xx = x + rx * scale + dx
                                if 0 <= xx * 3 < len(row):
                                    row[xx * 3:xx * 3 + 3] = bytes(color)
        x += 6 * scale


def metrics_for(png):
    d = os.path.dirname(png)
    mp = os.path.join(d, "metrics.jsonl")
    if not os.path.exists(mp):
        return None
    for line in open(mp):
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if m.get("png") == os.path.basename(png):
            return m
    return None


def caption(png):
    m = metrics_for(png)
    run = os.path.basename(os.path.dirname(png))
    l1 = "%s/%s" % (run, os.path.basename(png))
    if not m:
        return [l1, ""]
    w = m.get("window") or {}
    l2 = "t=%.1f p50=%.1f max=%.0fms %s" % (m.get("t", 0), w.get("ms_p50", 0) or 0, w.get("ms_max", 0) or 0, m.get("label") or "")
    return [l1, l2]


def build(out, imgs, cols=4, width=640, title=None, labels=None):
    tmp = tempfile.mkdtemp(prefix="qasheet_", dir=os.environ.get("TMPDIR"))
    tiles = []
    for i, p in enumerate(imgs):
        bmp = os.path.join(tmp, "%03d.bmp" % i)
        subprocess.run(["sips", "-Z", str(width), "-s", "format", "bmp", p, "--out", bmp],
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)
        try:
            tiles.append((p, read_bmp(bmp)))
        except Exception as e:
            print("skip %s: %s" % (p, e), file=sys.stderr)
    if not tiles:
        raise SystemExit("no images")
    tw = max(t[1][0] for t in tiles)
    th = max(t[1][1] for t in tiles)
    cap_h, pad, top = 44, 6, (40 if title else 0)
    cols = max(1, min(cols, len(tiles)))
    nrows = (len(tiles) + cols - 1) // cols
    W = cols * (tw + pad) + pad
    H = top + nrows * (th + cap_h + pad) + pad
    canvas = [bytearray(b"\x18\x18\x18" * W) for _ in range(H)]
    if title:
        draw_text(canvas, pad, 10, title, scale=3, color=(255, 220, 80), maxw=W - 2 * pad)
    for i, (p, (w, h, rows)) in enumerate(tiles):
        cx = pad + (i % cols) * (tw + pad)
        cy = top + pad + (i // cols) * (th + cap_h + pad)
        for y in range(h):
            canvas[cy + y][cx * 3:(cx + w) * 3] = rows[y]
        caps = labels[i] if labels and i < len(labels) else caption(p)
        if isinstance(caps, str):
            caps = [caps, ""]
        draw_text(canvas, cx + 2, cy + h + 4, "#%d %s" % (i + 1, caps[0]), scale=2, color=(255, 255, 255), maxw=tw - 4)
        draw_text(canvas, cx + 2, cy + h + 24, caps[1], scale=2, color=(160, 220, 255), maxw=tw - 4)
    write_png(out, W, H, canvas)
    for f in glob.glob(os.path.join(tmp, "*")):
        os.remove(f)
    os.rmdir(tmp)
    return W, H, len(tiles)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("imgs", nargs="*")
    ap.add_argument("--dir", action="append", default=[])
    ap.add_argument("--cols", type=int, default=4)
    ap.add_argument("--width", type=int, default=640)
    ap.add_argument("--title")
    a = ap.parse_intermixed_args()
    imgs = list(a.imgs)
    for d in a.dir:
        imgs += sorted(p for p in glob.glob(os.path.join(d, "*.png")))
    os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
    W, H, n = build(a.out, imgs, a.cols, a.width, a.title)
    print("sheet %s %dx%d tiles=%d" % (a.out, W, H, n))


if __name__ == "__main__":
    main()
