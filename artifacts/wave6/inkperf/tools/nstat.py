import sys,glob
import numpy as np
from PIL import Image
tags=sys.argv[1].split(","); ms=sys.argv[2].split(",")
for m in ms:
    for v in "01":
        for t in tags:
            a=np.asarray(Image.open(f"cap/{t}/m{m}/{v}.png").convert("RGB").resize((800,450),Image.BOX)).astype(float)[8:-8,8:-8]
            L=a@[.2126,.7152,.0722]; g=L[260:,:]; c=a.reshape(-1,3).mean(0)
            print(f"m{m} v{v} {t:10} mean {L.mean():5.1f} p5 {np.percentile(L,5):5.1f} p50 {np.percentile(L,50):5.1f} p95 {np.percentile(L,95):5.1f} <16 {100*(L<16).mean():4.1f}% ground p50 {np.percentile(g,50):5.1f} rgb {c[0]:.0f},{c[1]:.0f},{c[2]:.0f}")
