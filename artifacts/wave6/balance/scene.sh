#!/bin/bash
# scene.sh SCENARIO N BIN [ENV=V...] : N runs one after the other under one GPU lock
W=$HOME/.hermes/cache/scratch/w6/balance; Q=$HOME/.hermes/cache/scratch/w6; L=$Q/gpu.lock
sc=$1; n=$2; b=$3; shift 3; touch $Q/gpu.wait.BALANCE2
while :; do first=$(ls -tr $Q/gpu.wait.* 2>/dev/null | head -1)
 if [ "$first" = "$Q/gpu.wait.BALANCE2" ]; then mkdir $L 2>/dev/null && break; fi; sleep 7; done
rm -f $Q/gpu.wait.BALANCE2; trap 'rmdir $L 2>/dev/null' EXIT; echo "BALANCE $(date +%T)" > $Q/gpu.who
for i in $(seq $n); do o=$W/scenes/$sc.$i; rm -rf $o; mkdir -p $o
 (cd $W/tree && env CO_AI_LOG=1 CO_CAMPAIGN_TRACE=$o/trace.jsonl "$@" $W/bin/$b --scenario $sc --shots $o --width 1280 --height 720 > $o/run.log 2>&1) & p=$!
 (sleep 120; kill $p 2>/dev/null) & w=$!; wait $p; kill $w 2>/dev/null; done
