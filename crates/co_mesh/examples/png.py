"""PPM -> PNG next to it, then removes the PPM: uv run --with pillow python png.py a.ppm ..."""
import os
import sys

from PIL import Image

for p in sys.argv[1:]:
    Image.open(p).save(p[:-4] + ".png")
    os.remove(p)
