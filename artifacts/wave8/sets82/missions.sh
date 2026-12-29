#!/bin/bash
# missions.sh <tag> <bin> <env or -> <id>.. : one mission per lock hold, frames deleted, one line each
cd /Users/macmax/.hermes/cache/scratch/w8/tree || exit 1
W=$HOME/.hermes/cache/scratch/w8; L=$W/gpu.lock; tag=$1; bin=$2; en=$3; shift 3
O=$HOME/.hermes/cache/scratch/verify3/$tag; R=$W/sets82/result_$tag.txt; mkdir -p "$O"
trap '[ -n "$got" ] && rmdir "$L" 2>/dev/null' EXIT
for id in "$@"; do
 got=; for _ in $(seq 720); do mkdir "$L" 2>/dev/null && { got=1; break; }; sleep 5; done
 [ -n "$got" ] || { echo "m$id no lock" >> "$R"; exit 1; }
 if [ "$en" = - ]; then python3 tools/qa/w5mission.py "$tag" "$id" --bin "$bin" --max-siblings 99; else python3 tools/qa/w5mission.py "$tag" "$id" --bin "$bin" --env "$en" --max-siblings 99; fi | cut -c1-900 >> "$R"
 rmdir "$L"; got=
 python3 - "$O/m$id" "$id" >> "$R" <<'P'
import json,sys,os,glob
d,i=sys.argv[1:]
last={};n=0;first={}
def flat(o):
    c=o.get("counters") if isinstance(o.get("counters"),dict) else o
    return c
for l in open(d+"/metrics.jsonl",errors="replace"):
    try: o=json.loads(l)
    except Exception: continue
    c=flat(o); n+=1
    for k,v in c.items():
        if k.startswith("door"):
            if v and k not in first: first[k]=o.get("t")
            last[k]=v
print("   m%s doors"%i,{k:round(v,2) for k,v in last.items() if isinstance(v,(int,float)) and k!="doors_us"},"first",{k:v for k,v in first.items() if "guard" in k},"lines",n)
P
 rm -f "$O/m$id"/*.png
 sleep 30
done
echo DONE >> "$R"
