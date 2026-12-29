"""an.py DIR.. [--win a,b] : ms50, objectives, alarm, every rise of a guard over 0.25/0.5/0.8/1.0 and what stood where"""
import json,sys,os,statistics as st,math
args=[a for a in sys.argv[1:] if not a.startswith('--')]
win=next((tuple(map(float,a[6:].split(','))) for a in sys.argv if a.startswith('--win=')),None)
def rows(f):
    for l in open(f,errors='replace'):
        try: yield json.loads(l)
        except Exception: pass
for d in args:
    ms=[r['window']['ms_p50'] for r in rows(d+'/metrics.jsonl') if 'window' in r] if os.path.exists(d+'/metrics.jsonl') else []
    print('==',d.split('scratch/')[-1],'ms50',round(st.median(ms),1) if ms else None,'max',round(max(ms),1) if ms else None)
    prev={};al=False;done=0;last=None
    for x in rows(d+'/trace.jsonl'):
        last=x
        p=x['pos']
        if x['alarm'] and not al: al=True; print(f"  {x['run']:.1f} ALARM pos {[round(v,1) for v in p]}")
        if len(x['done'])>done: done=len(x['done']); print(f"  {x['run']:.1f} OBJ {x['done'][-1]}")
        for h in x.get('hits',[]): print(f"  {x['run']:.1f} HIT {[round(v,1) for v in h]}") if h[0]!=950 else None
        for b in x.get('bots',[]):
            i,bx,by,bz,yaw,aw=b[:6]; q=prev.get(i,0.0)
            for th in (0.25,0.5,0.8,1.0):
                if q<th<=aw+1e-6: print(f"  {x['run']:.1f} bot{i} {q:.2f}->{aw:.2f} at ({bx:.1f},{by:.1f},{bz:.1f}) yaw {yaw:.0f} agent {[round(v,1) for v in p]} {x.get('gait')} d {math.dist((bx,by,bz),p):.1f}"); break
            prev[i]=aw
        if win and win[0]<=x['run']<=win[1]:
            near=sorted(x.get('bots',[]),key=lambda b:math.dist(b[1:4],p))[:3]
            print('    ',x['run'],[round(v,1) for v in p],x.get('gait'),[(b[0],round(b[1],1),round(b[2],1),round(b[3],1),round(b[4]),round(b[5],2)) for b in near])
    if last: print('  END',round(last['run'],1),'hp',round(last['hp']),'alarm',last['alarm'])
