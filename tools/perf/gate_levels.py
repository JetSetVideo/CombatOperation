"""Gate frame times: every level, each config, A/B/A. python3 tools/perf/gate_levels.py OUT.jsonl [missions] ; holds the GPU lock."""
import json,os,re,subprocess,sys,time
R=os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
L=os.path.expanduser('~/.hermes/cache/scratch/w6/gpu.lock')
out=sys.argv[1]; ms=[int(x) for x in sys.argv[2].split(',')] if len(sys.argv)>2 else range(0,12)
C={'on':{},'off':{'CO_W6_OFF':'ALL'},'on15':{'CO_RENDER_SCALE':'1.5'}}
os.mkdir(L)
try:
    for m in ms:
        for c in ('on','off','on15','on'):
            e=dict(os.environ,CO_AI_PASSIVE='1',CO_NO_MENU='1',**C[c])
            p=subprocess.run(['caffeinate','-dims',R+'/target/debug/combat_operation','--scenario','tour','--mission',str(m),'--duration','6'],cwd=R,env=e,capture_output=True,text=True)
            x=re.search(r'\[harness\] SUMMARY (.*)',p.stdout)
            if not x: print(m,c,'NO SUMMARY',p.stderr[-300:],flush=True); continue
            s=json.loads(x[1]); f=s['frame_time']
            d=dict(m=m,cfg=c,p50=round(f['ms_p50'],2),p95=round(f['ms_p95'],2),load=round(os.getloadavg()[0],1),unf=s['window']['unfocused_frames'])
            open(out,'a').write(json.dumps(d)+'\n'); print(d,flush=True)
finally: os.rmdir(L)
