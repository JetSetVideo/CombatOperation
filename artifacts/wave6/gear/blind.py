import glob,sys
from PIL import Image,ImageDraw
# full-resolution crops of the 1080-line page, enlarged 4x (nearest), 6 men per row, no key shown
for part,ms in enumerate([(0,1,2,3),(4,5,6,7),(8,9,10,11)]):
    o=Image.new("RGB",(1560,1080))
    for r,m in enumerate(ms):
        im=Image.open(sorted(glob.glob(f"look/blind_m{m}/*.png"))[-1]).convert("RGB"); W,H=im.size; k=H/1080
        f=H/2/0.48773; cx=lambda i:W/2+f*(i-2.5)*1.05/15
        for i in range(6):
            x=cx(i); c=im.crop((int(x-32*k),int(H/2-50*k),int(x+32*k),int(H/2+17*k))).resize((256,268),0)
            o.paste(c,(i*260,r*270))
        ImageDraw.Draw(o).text((4,r*270+4),f"M{m}",fill=(255,0,255))
    o.save(f"b{part}.png")
