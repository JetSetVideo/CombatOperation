import sys,glob,json,os
from PIL import Image,ImageDraw
d,out=sys.argv[1:3]
want=[int(x) for x in sys.argv[3].split(',')] if len(sys.argv)>3 else None
fs=sorted(glob.glob(d+'/*.png'))
lab=[k['label'] for k in json.load(open(os.path.join(os.path.dirname(__file__),'../../../crates/co_game/scenarios/frame8_'+os.path.basename(d.rstrip('/')).split('_')[0]+'.json')))['keys']]
if want: fs=[fs[i-1] for i in want]; lab=[lab[i-1] for i in want]
c=2 if len(fs)<=4 else 3; w=960 if c==2 else 800; h=w*9//16
im=Image.new('RGB',(w*c,h*((len(fs)+c-1)//c)))
for i,f in enumerate(fs):
    p=Image.open(f).convert('RGB').resize((w,h),Image.LANCZOS); ImageDraw.Draw(p).text((8,6),f'{i+1} '+lab[i],fill=(255,0,0),stroke_width=2,stroke_fill=(255,255,255),font_size=22)
    im.paste(p,(w*(i%c),h*(i//c)))
im.save(out,quality=85)
