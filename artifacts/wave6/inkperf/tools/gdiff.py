import sys
import numpy as np
from PIL import Image
a,b=sys.argv[1:3]
for m in sys.argv[3].split(","):
    for v in "01":
        x,y=[np.asarray(Image.open(f"cap/{t}/m{m}/{v}.png").convert("RGB")).astype(int) for t in (a,b)]
        d=abs(x-y).max(2); print(f"m{m} v{v} {a} vs {b}: >8 {100*(d>8).mean():.3f}%  mean {d.mean():.3f}")
