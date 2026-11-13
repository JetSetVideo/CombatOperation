#!/bin/bash
# CAMPAIGN: run mission scenarios in 3 parallel queues. usage: batch.sh <tag-prefix> <ids...>
cd "$(dirname "$0")/../.." || exit 1
pre=$1; shift
ids=("$@")
q() { for i in "$@"; do artifacts/campaign/runmission.sh mission_${i}_run ${pre}m$i; done; }
a=(); b=(); c=()
n=0; for i in "${ids[@]}"; do case $((n % 3)) in 0) a+=($i);; 1) b+=($i);; 2) c+=($i);; esac; n=$((n+1)); done
q "${a[@]}" & q "${b[@]}" & q "${c[@]}" & wait
echo BATCH DONE
