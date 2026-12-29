"""Which row costs the frame? python3 tools/perf/gate_rows.py OUT.jsonl M ROW[,ROW..] ...  every row on, then each group off, base repeated last"""
import json,os,re,subprocess,sys
R=os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))); L=os.path.expanduser('~/.hermes/cache/scratch/w6/gpu.lock')
out,m,g=sys.argv[1],sys.argv[2],sys.argv[3:]; os.mkdir(L)
try:
    for off in ['']+g+['']:
        e=dict(os.environ,CO_AI_PASSIVE='1',CO_NO_MENU='1',CO_W6_ON='ALL',CO_W6_OFF=off)
        p=subprocess.run(['caffeinate','-dims',R+'/target/debug/combat_operation','--scenario','tour','--mission',m,'--duration','6'],cwd=R,env=e,capture_output=True,text=True)
        s=json.loads(re.search(r'\[harness\] SUMMARY (.*)',p.stdout)[1]); f=s['frame_time']
        d=dict(m=int(m),off=off,p50=round(f['ms_p50'],2),p95=round(f['ms_p95'],2),cpu=s['main_update_us']['p50'],rcpu=s['render_cpu_us']['p50'],acq=s['render_acquire_us']['p50'])
        open(out,'a').write(json.dumps(d)+'\n'); print(d,flush=True)
finally: os.rmdir(L)
