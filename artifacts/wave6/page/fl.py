import json,sys,os
full='-v' in sys.argv
for f in [a for a in sys.argv[1:] if a!='-v']:
    L=[]
    for x in open(f):
        try: L.append(json.loads(x))
        except Exception: pass
    w=[x for x in L if x['n']>31]
    ms=sorted(x['ms'] for x in w); p50=ms[len(ms)//2]
    print('== %s frames %d pipelines %d (at frame 31: %d) p50 %.0f p95 %.0f max %.0f boot max %.0f sum %.0f late pipelines %d'%(f.split('/')[-2],len(L),L[-1]['pipelines'],L[31]['pipelines'],p50,ms[int(len(ms)*.95)],ms[-1],max(x['ms'] for x in L[1:32]),sum(x['ms'] for x in L[1:32]),sum(len(x['new']) for x in w)))
    done=set()
    for i,x in enumerate(L):
        first=[k for k in x['what'] if k not in done]; done|=set(x['what'])
        # the length of frame n contains the drawing of frame n (log runs at the end of the main update, the drawing follows)
        nxt=L[i+1]['ms'] if i+1<len(L) else 0
        if first or (x['n']>31 and (x['new'] or x['ms']>max(5*p50,120))): print('  %d t%.2f %.0f ms, next %.0f'%(x['n'],x['t'],x['ms'],nxt),('FIRST '+','.join(first)) if first else '',*(['\n      '+(n if full else n[:110]) for n in x['new']]))
