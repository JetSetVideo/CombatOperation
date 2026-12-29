"""Before / after sheets: uv run --with pillow python sheet.py OUT.png COLS SCALE [crop x0 y0 x1 y1 in 0..1] -- a.png b.png ...
Each picture carries its folder and file name."""
import sys
from PIL import Image, ImageDraw
i = sys.argv.index("--")
out, cols, scale, crop = sys.argv[1], int(sys.argv[2]), float(sys.argv[3]), [float(x) for x in sys.argv[4:i]]
tiles = []
for p in sys.argv[i + 1:]:
    im = Image.open(p).convert("RGB")
    if crop:
        w, h = im.size
        im = im.crop((int(crop[0] * w), int(crop[1] * h), int(crop[2] * w), int(crop[3] * h)))
    im = im.resize((int(im.width * scale), int(im.height * scale)), Image.LANCZOS)
    ImageDraw.Draw(im).text((4, 2), "/".join(p.split("/")[-2:]), fill=(255, 0, 200))
    tiles.append(im)
w, h = max(t.width for t in tiles), max(t.height for t in tiles)
rows = -(-len(tiles) // cols)
sheet = Image.new("RGB", (w * cols, h * rows), (255, 255, 255))
for k, t in enumerate(tiles):
    sheet.paste(t, (k % cols * w, k // cols * h))
sheet.save(out)
print(out, sheet.size)
