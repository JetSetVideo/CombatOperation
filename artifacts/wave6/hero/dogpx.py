# Share of the dog's screen box (front camera) that stands out from the ground: guards' green, or paler than the ground.
import json,os,math,sys
from PIL import Image
import numpy as np
cam=np.array([16.6,1.7,40.0]); la=np.array([18.2,0.8,26.0]); f=la-cam; f/=np.linalg.norm(f)
r=np.cross(f,[0,1,0]); r/=np.linalg.norm(r); u=np.cross(r,f)
def px(p,w,h):
    d=np.array(p)-cam; z=d@f; k=h/2/math.tan(math.radians(20)); return w/2+(d@r)/z*k, h/2-(d@u)/z*k
for v in sys.argv[1:]:
    for l in open(v+"/metrics.jsonl"):
        d=json.loads(l); c=d["counters"]
        if not d.get("png") or d["t"]>=13 or "dog_x" not in c: continue
        x,y,z=c["dog_x"],c["dog_y"],c["dog_z"]; m=math.dist((x,z),(16.6,40))
        if not 9.5<m<13.6: continue
        im=np.asarray(Image.open(v+"/"+os.path.basename(d["png"])).convert("RGB")).astype(float)/255; h,w=im.shape[:2]
        (x0,y0),(x1,y1)=px((x-.28,y+.85,z),w,h),px((x+.28,y,z),w,h)
        b=im[int(y0):int(y1),int(min(x0,x1)):int(max(x0,x1))]; R,G,B=b[...,0],b[...,1],b[...,2]
        green=(G>R*1.35)&(G>.38); pale=(R>.6)&(G>.5)
        print(v,"%.1f m green %.3f pale %.4f"%(m,green.mean(),pale.mean()))
