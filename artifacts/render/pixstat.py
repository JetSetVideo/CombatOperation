"""RENDER lane pixel stats: `uv run --with pillow --with numpy python artifacts/render/pixstat.py IMG x1 y1 x2 y2`
Prints mean luma, ink fraction (luma < 0.12), the luma histogram's dominant levels
(bins holding >= 3 % of pixels, 32 bins) and a 'banding' score = share of pixels in
the top-4 bins (cel shading -> high; smooth gradients -> low)."""
import sys
import numpy as np
from PIL import Image

img = np.asarray(Image.open(sys.argv[1]).convert("RGB")).astype(np.float32) / 255.0
if len(sys.argv) >= 6:
    x1, y1, x2, y2 = map(int, sys.argv[2:6])
    img = img[y1:y2, x1:x2]
y = img[..., 0] * 0.2126 + img[..., 1] * 0.7152 + img[..., 2] * 0.0722
hist, edges = np.histogram(y, bins=32, range=(0, 1))
share = hist / hist.sum()
top = np.sort(share)[::-1][:4].sum()
levels = [f"{edges[i]:.2f}:{share[i]*100:.0f}%" for i in range(32) if share[i] >= 0.03]
rgb = img.reshape(-1, 3).mean(0)
print(f"mean_luma={y.mean():.3f} ink_frac={(y < 0.12).mean():.3f} white_frac={(y > 0.9).mean():.3f} "
      f"top4_bins={top:.2f} mean_rgb=({rgb[0]:.2f},{rgb[1]:.2f},{rgb[2]:.2f}) levels=[{' '.join(levels)}]")
