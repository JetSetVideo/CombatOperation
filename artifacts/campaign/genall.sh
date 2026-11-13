#!/bin/bash
# CAMPAIGN: regenerate routes (routegen) + every mission_<id>_run.json with the per-light stealth profile.
# night 1/4/5/8: all objectives, watch 8 @ 14 m; dusk/dawn 2/7/9 and day 3/6/10: required objectives only,
# watch 20 @ 30 m (daylight detection reaches 20-35 m, AI detection table).
cd "$(dirname "$0")/../.." || exit 1
RG="cargo run -q --release --manifest-path artifacts/campaign/routegen/Cargo.toml"
export CARGO_TARGET_DIR=$PWD/target-campaign
for i in 1 4 5 8; do $RG $i >/dev/null 2>&1; done
for i in 2 3 6 7 9 10; do CAMPAIGN_SKIP_OPT=1 CAMPAIGN_WATCH=20 CAMPAIGN_WATCH_M=30 $RG $i >/dev/null 2>&1; done
for i in 1 4 5 8; do python3 artifacts/campaign/route2goto.py $i --sneak-m 14 --hear-m 15 --crouch-m 7 "$@"; done   # night
for i in 2 7 9; do python3 artifacts/campaign/route2goto.py $i --sneak-m 20 --hear-m 15 --crouch-m 9 "$@"; done     # dusk/dawn
for i in 3 6 10; do python3 artifacts/campaign/route2goto.py $i --sneak-m 25 --hear-m 15 --crouch-m 12 "$@"; done   # day
