"""Paired mission runs, wave-6 rows on / off back to back, with the frame time each run really had.
python3 tools/qa/w6pairs.py TAG BIN REPS M [M ...]   (W6_ON=CO_W6_ON=ALL: 'on' = every row)  -> artifacts/qa/w5/pairs_TAG.jsonl + a table"""
import glob,json,os,statistics as st,subprocess,sys
R=os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))); V=os.path.expanduser('~/.hermes/cache/scratch/verify3/')
tag,binp,reps=sys.argv[1],sys.argv[2],int(sys.argv[3]); ms=sys.argv[4:]; out=f'{R}/artifacts/qa/w5/pairs_{tag}.jsonl'; os.makedirs(os.path.dirname(out),exist_ok=True)
def ms50(d):
    v=[]
    for l in open(d+'/metrics.jsonl',errors='replace') if os.path.exists(d+'/metrics.jsonl') else []:
        try: v.append(json.loads(l)['window']['ms_p50'])
        except Exception: pass
    return round(st.median(v),1) if v else None
for r in range(reps):
    for m in ms:
        for c in (('on','off') if r%2==0 else ('off','on')):
            t=f'{tag}_{c}{r}'
            a=['python3',R+'/tools/qa/w5mission.py',t,m,'--bin',binp,'--max-siblings','9','--max-s','600']+(['--env','CO_W6_OFF=ALL'] if c=='off' else ['--env',os.environ['W6_ON']] if os.environ.get('W6_ON') else [])
            subprocess.run(a,capture_output=True,text=True)
            L=[json.loads(l) for l in open(f'{R}/artifacts/qa/w5/missions_{t}.log') if l.startswith('{')]
            d=[x for x in L if str(x['mission'])==m][-1]
            e=dict(m=int(m),cfg=c,rep=r,end='completed' if d.get('completed') else 'dead' if d.get('dead') else 'stuck' if d.get('stuck') else 'cut',t=round(d.get('time_s') or d.get('final_run_s') or 0),grade=d.get('grade'),alarm=d.get('alarm'),dmg=round(d.get('damage_taken') or 0),env=d['env'],ms50=ms50(f'{V}{t}/m{m}'),load=round(os.getloadavg()[0],1))
            open(out,'a').write(json.dumps(e)+'\n'); print(e,flush=True)
