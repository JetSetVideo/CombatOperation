#!/bin/bash
# Two real processes on localhost: host + joiner. Usage: artifacts/net/run_duo.sh <run> [netsim]
cd /Users/macmax/Desktop/CombatOperation
RUN=${1:-duo}; NS=${2:-}
OUT=artifacts/shots/w1b-net/$RUN; mkdir -p $OUT
EXTRA=""; [ -n "$NS" ] && EXTRA="--netsim $NS"
uptime > $OUT/uptime.txt
./target/debug/combat_operation --scenario net_host --shots $OUT/host --host 7777 --width 1280 --height 720 > $OUT/host.log 2>&1 &
HP=$!
sleep 6
./target/debug/combat_operation --scenario net_join --shots $OUT/join --join 127.0.0.1:7777 --width 1280 --height 720 $EXTRA > $OUT/join.log 2>&1
wait $HP
uptime >> $OUT/uptime.txt
grep "^\[net\]" $OUT/host.log | tail -6
grep "^\[net\]" $OUT/join.log | tail -6
