# Pixel stats for DESTRUCTION screenshots: flame-orange pixel count + bbox, dark-debris count.
# usage: uv run --with pillow python artifacts/destruction/pixstat.py <png> [<png>...]
import sys
from PIL import Image

for path in sys.argv[1:]:
    im = Image.open(path).convert("RGB")
    w, h = im.size
    small = im.resize((w // 4, h // 4))
    px = small.load()
    sw, sh = small.size
    n = 0
    xs, ys = [], []
    for y in range(sh):
        for x in range(sw):
            r, g, b = px[x, y]
            # unlit flame material srgb(1.0, 0.55, 0.12) -> (255, 140, 31) +- ink/tonemap
            inside = 400 <= x * 4 <= 2800 and 300 <= y * 4 <= 1500  # skip HUD corners
            if inside and r > 200 and 90 < g < 190 and b < 90 and r - g > 60:
                n += 1
                xs.append(x * 4)
                ys.append(y * 4)
    xs.sort()
    ys.sort()
    q = lambda v, f: v[int(f * (len(v) - 1))]
    bbox = (q(xs, 0.05), q(ys, 0.05), q(xs, 0.95), q(ys, 0.95)) if xs else None
    print(f"{path}: {w}x{h} flame_px_central(1/16 sample)={n} frac={n / (sw * sh):.4f} bbox5-95%={bbox}")
