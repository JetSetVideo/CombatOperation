"""Tally docs/<wave>/council/votes/*.md: `<ID>: <1-5> — reason` lines + `ORDER:` (Borda, 12 points for first)."""
import re,sys,glob,os,statistics as st,collections
d=sys.argv[1]; V=collections.defaultdict(dict); B=collections.Counter(); O={}; bad=[]
for f in sorted(glob.glob(d+'/votes/*.md')):
    who=os.path.basename(f)[:-3]
    for l in open(f):
        m=re.match(r'[-*\s`]*([A-Z]+-[\w-]*\d+|[A-Z]+[- ][A-I]\d)[`*]*:\s*\**([1-5])\b',l)
        if m:
            i=m[1]
            if i.split('-')[0]==who: bad.append((who,i)); continue
            V[i][who]=int(m[2])
        m=re.match(r'[-*\s`]*ORDER[`*]*:\s*(.*)',l)
        if m:
            O[who]=re.findall(r'\b[A-I]\d\b',m[1])[:12]
            for k,r in enumerate(O[who]): B[r]+=12-k
print('voters',{w:sum(w in x for x in V.values()) for w in O},'self-votes dropped',len(bad))
print('ORDER (Borda):',' '.join(f'{r}={p}' for r,p in B.most_common()))
for w in O: print(' ',w,' '.join(O[w]))
R=sorted(V.items(),key=lambda x:(-st.mean(x[1].values()),x[0]))
print('| id | mean | median | n | votes |\n|---|---|---|---|---|')
for i,x in R: print(f'| {i} | {st.mean(x.values()):.2f} | {st.median(x.values()):g} | {len(x)} | '+' '.join(f'{w}{s}' for w,s in sorted(x.items()))+' |')
