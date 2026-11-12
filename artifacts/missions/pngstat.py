#!/usr/bin/env python3
"""MISSIONS pixel stats (stdlib only). usage: pngstat.py <png> [x0 y0 x1 y1 as fractions]
Prints: size, paper fraction (beige), ink fraction (near black), red fraction (stamp red), bright pixels in bottom 2.5%."""
import struct, sys, zlib


def read_png(path):
    d = open(path, 'rb').read(); i = 8; idat = b''
    while i < len(d):
        l = struct.unpack('>I', d[i:i + 4])[0]; t = d[i + 4:i + 8]; c = d[i + 8:i + 8 + l]
        if t == b'IHDR':
            w, h, bd, ct = struct.unpack('>IIBB', c[:10])
        if t == b'IDAT':
            idat += c
        i += 12 + l
    raw = zlib.decompress(idat); bpp = 4 if ct == 6 else 3; stride = w * bpp; rows = []; prev = bytearray(stride); p = 0
    for _ in range(h):
        f = raw[p]; p += 1; line = bytearray(raw[p:p + stride]); p += stride
        for x in range(stride):
            a = line[x - bpp] if x >= bpp else 0; b = prev[x]; c = prev[x - bpp] if x >= bpp else 0
            if f == 1: line[x] = (line[x] + a) & 255
            elif f == 2: line[x] = (line[x] + b) & 255
            elif f == 3: line[x] = (line[x] + ((a + b) >> 1)) & 255
            elif f == 4:
                pa = abs(b - c); pb = abs(a - c); pc = abs(a + b - 2 * c)
                line[x] = (line[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        rows.append(line); prev = line
    return w, h, bpp, rows


w, h, bpp, rows = read_png(sys.argv[1])
fx = [float(v) for v in sys.argv[2:6]] if len(sys.argv) >= 6 else [0, 0, 1, 1]
x0, y0, x1, y1 = int(fx[0] * w), int(fx[1] * h), int(fx[2] * w), int(fx[3] * h)
paper = ink = red = tot = 0
for y in range(y0, y1):
    for x in range(x0, x1):
        r, g, b = rows[y][x * bpp:x * bpp + 3]; tot += 1
        if r > 215 and g > 205 and b > 175 and r - b > 20: paper += 1
        elif max(r, g, b) < 40: ink += 1
        elif r > 150 and g < 80 and b < 80: red += 1
bot = sum(1 for y in range(int(h * 0.975), h) for x in range(w) if max(rows[y][x * bpp:x * bpp + 3]) > 60)
print(f"{w}x{h} region={x0},{y0}-{x1},{y1} paper={paper/tot:.3f} ink={ink/tot:.3f} red={red/tot:.4f} bottom_bright_px={bot}")
