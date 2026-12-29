"""What each guard believed when his state changed, and how wrong he was: `beliefs.py <tag>/m<N>` after a mission run with
CO_AI_LOG=1 (w5mission.py --env CO_AI_LOG=1). A far man who is right to the decimetre without eyes, ears, voice or radio is a leak."""
import re,sys,json,math,os
V=os.path.expanduser('~/.hermes/cache/scratch/verify3/')
for a in sys.argv[1:]:
    d=V+a
    rows=[]
    for l in open(d+'/run.log',errors='replace'):
        m=re.match(r'\[ai\] ([\d.]+) (bot\d+) (\w+)->(\w+) .*cause (\w*) sight ([\d.]+) heard ([\d.]+) .* at \(([^)]*)\).* agent \(([^)]*)\).*knows (.*) by (\w*)',l)
        if m: rows.append(m.groups())
    print('==',a,len(rows),'changes')
    for t,b,f,to,c,s,h,at,ag,kn,by in rows:
        k=re.findall(r'-?[\d.]+',kn)
        if len(k)<3 or to in('unaware','suspicious') and f!='unaware': continue
        P=lambda x:[float(v) for v in x.split(',')]
        k=[float(x) for x in k[:3]]; g=P(ag); p=P(at)
        err=math.dist(k,g); far=math.dist(p,g)
        if f!=to: print(f'{t:>7} {b} {f}->{to} by {by or c:8} sight {s} heard {h} | {far:5.1f} m from him, wrong by {err:5.1f} m')
    mx={}
    for l in open(d+'/metrics.jsonl',errors='replace'):
        for k in('hunt_us_max','hunt_cpu_max','ai_nav_rebuilds','hunt_door','hunt_words','hunt_looks','doors_guard','ai_shots_fired','ai_challenges','ai_player_hits'):
            m=re.search(r'"%s":\s*([-\d.e+]+)'%k,l)
            if m: mx[k]=max(mx.get(k,0),float(m[1]))
    try:
        c=json.load(open(d+'/summary.json')).get('counters_us',{})
        for k in('hunt_us','ai_nav_rebuild_us'):
            if k in c: mx[k]=(round(c[k]['p50']),round(c[k]['p95']))
    except Exception: pass
    print('  ',mx)
