#!/bin/bash
# run.sh TAG MISSION MAXS [ENV=V ...]  one mission under the GPU lock, private build ; ENV NORUNLOCK=1 skips the lock
W=$HOME/.hermes/cache/scratch/w6/balance; L=$HOME/.hermes/cache/scratch/w6/gpu.lock; Q=$HOME/.hermes/cache/scratch/w6
tag=$1; m=$2; maxs=$3; shift 3
touch $Q/gpu.wait.BALANCE
while :; do
  first=$(ls -tr $Q/gpu.wait.* 2>/dev/null | head -1)
  if [ "$first" = "$Q/gpu.wait.BALANCE" ] || [ $(( $(date +%s) - $(stat -f %m "$first") )) -gt 1500 ]; then mkdir $L 2>/dev/null && break; fi
  if [ -d $L ] && [ $(( $(date +%s) - $(stat -f %m $L) )) -gt 900 ] && ! pgrep -x combat_operation >/dev/null; then rmdir $L; fi
  sleep 10
done
trap 'rmdir $L 2>/dev/null' EXIT; rm -f $Q/gpu.wait.BALANCE; echo "BALANCE $(date +%T)" > $Q/gpu.who
E=(--env CO_AI_LOG=1); for e in "$@"; do E+=(--env "$e"); done
BIN=${BIN:-$W/tree/target/debug/combat_operation}
cd $W/tree && python3 tools/qa/w5mission.py $tag $m --bin $BIN --max-siblings 9 --max-s $maxs "${E[@]}" | cut -c1-300
python3 $W/an.py $HOME/.hermes/cache/scratch/verify3/$tag/m$m
grep -h '^\[ai\]' $HOME/.hermes/cache/scratch/verify3/$tag/m$m/run.log | wc -l
