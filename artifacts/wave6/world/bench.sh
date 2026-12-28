#!/bin/bash
# M0 test bench. usage: artifacts/wave6/world/bench.sh <scenario> <shots dir> [game args]   (take the GPU lock first)
# CO_W6_BENCH=1 builds the bench; CO_AI_NO_POSTS=1 keeps the guards on their marks (else they walk to cover posts).
cd "$(dirname "$0")/../../.." || exit 1
sc=$1; out=$2; shift 2
CO_W6_BENCH=1 CO_AI_NO_POSTS=1 "${BIN:-./target/debug/combat_operation}" --scenario "$sc" --shots "$out" "$@"
