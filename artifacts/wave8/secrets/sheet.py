"""Contact sheet: uv run --with pillow python3 artifacts/wave8/secrets/sheet.py <out.jpg> <columns> <width px> <png>..."""
import sys
from PIL import Image, ImageDraw

out, cols, w = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
files = sys.argv[4:]
h = w * 9 // 16
rows = (len(files) + cols - 1) // cols
page = Image.new("RGB", (cols * w, rows * h))
for i, f in enumerate(files):
    im = Image.open(f).convert("RGB").resize((w, h), Image.LANCZOS)
    ImageDraw.Draw(im).text((6, 4), "/".join(f.split("/")[-2:]), fill=(255, 40, 160))
    page.paste(im, (i % cols * w, i // cols * h))
page.save(out, quality=86)
