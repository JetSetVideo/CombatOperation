# four native-size crops (no scaling) of 960x700: door, window, ceiling corner, eave
import sys,glob
from PIL import Image
out=Image.new('RGB',(1920,1400))
for i,a in enumerate(sys.argv[2:6]):
    f,x,y=a.rsplit(':',2)
    p=Image.open(sorted(glob.glob(f))[0]).convert('RGB'); x,y=int(x),int(y)
    out.paste(p.crop((x,y,x+960,y+700)),(960*(i%2),700*(i//2)))
out.save(sys.argv[1],quality=88)
