"""Distance-field atlases of the drawn sound words (LetterPass), one per era.
  uv run --with pillow --with numpy --with scipy python make.py        (in this directory)
Writes era<k>.png (R, G, B = three hands of the same letter, so that no two neighbours in OOOO look alike) and era<k>.json.
Field: 0.5 = outline, 1 = `spread` inside, 0 = `spread` outside. Units of the json: cap heights, y up, origin on the baseline."""
import json
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import distance_transform_edt, gaussian_filter, map_coordinates, zoom

ERAS = ["../ComicNeue-Bold.ttf", "../Bangers-Regular.ttf", "../PermanentMarker-Regular.ttf", "../Anton-Regular.ttf"]
SPARE = "../ComicNeue-Bold.ttf"
CHARS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!?.,-'\u00a1\u00bf\u00c9\u00e9\u00c0\u00e0\u012a\u012b"
SIZE, CAP, SPREAD, OVER = 2048, 118, 0.25, 2


def warp(a, seed, amp):
    """The same letter by a hand that never repeats itself."""
    if amp == 0:
        return a
    r = np.random.default_rng(seed)
    f = [gaussian_filter(r.standard_normal(a.shape), CAP * OVER * 0.22, mode="wrap") for _ in range(2)]
    f = [g / np.abs(g).max() * amp * CAP * OVER for g in f]
    y, x = np.mgrid[0 : a.shape[0], 0 : a.shape[1]].astype(np.float32)
    return map_coordinates(a, [y + f[0], x + f[1]], order=1, mode="constant")


def main():
    for era, path in enumerate(ERAS):
        big = ImageFont.truetype(path, 1000)
        x0, y0, x1, y1 = big.getbbox("H", anchor="ls")
        px = 1000 * CAP * OVER / (y1 - y0)
        missing = big.getmask("\uffff").getbbox(), []
        font, spare_big = ImageFont.truetype(path, round(px)), ImageFont.truetype(SPARE, 1000)
        sb = spare_big.getbbox("H", anchor="ls")
        spare = ImageFont.truetype(SPARE, round(1000 * CAP * OVER / (sb[3] - sb[1])))
        from fontTools.ttLib import TTFont
        cmap = TTFont(path).getBestCmap()
        atlas = np.zeros((SIZE, SIZE, 3), np.uint8)
        out, cx, cy, row = {}, 0, 0, 0
        pad = int(CAP * SPREAD) + 2
        for ch in CHARS:
            f = font if ord(ch) in cmap else spare
            if ord(ch) not in cmap:
                missing[1].append(ch)
            l, t, r, b = f.getbbox(ch, anchor="ls")
            w, h = (r - l) // OVER + 2 * pad + 1, (b - t) // OVER + 2 * pad + 1
            if cx + w > SIZE:
                cx, cy, row = 0, cy + row, 0
            assert cy + h <= SIZE, "atlas full"
            im = Image.new("L", (w * OVER, h * OVER), 0)
            ImageDraw.Draw(im).text((pad * OVER - l, pad * OVER - t), ch, font=f, anchor="ls", fill=255)
            a = np.asarray(im, np.float32) / 255
            for k, amp in enumerate([0.0, 0.035, 0.05]):
                m = warp(a, ord(ch) * 7 + k, amp) > 0.5
                d = distance_transform_edt(m) - distance_transform_edt(~m)
                d = zoom(d, 1 / OVER, order=1, grid_mode=True, mode="grid-constant") / OVER
                atlas[cy : cy + h, cx : cx + w, k] = np.clip(0.5 + d / (2 * SPREAD * CAP), 0, 1)[:h, :w] * 255
            c = CAP * OVER
            out[ch] = [round(v, 5) for v in [cx / SIZE, cy / SIZE, w / SIZE, h / SIZE, l / c - pad / CAP, -b / c - pad / CAP, w / CAP, h / CAP, f.getlength(ch) / c]]
            cx, row = cx + w, max(row, h)
        Image.fromarray(atlas).save(f"era{era}.png", optimize=True)
        json.dump({"spread": SPREAD, "glyphs": out}, open(f"era{era}.json", "w"), ensure_ascii=True)
        print(era, path, "used rows", cy + row, "from spare font:", "".join(missing[1]))


main()
