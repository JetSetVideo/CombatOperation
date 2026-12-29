#!/bin/bash
# Pictures of the hidden places: bash artifacts/wave8/secrets/shoot.sh <look|take|clue> <level>...   (at most 7 levels per hold, 15 with clue)
# Frames go to scratch/w8/secrets/<look|take>_m<id>. Holds the window lock for the whole batch, never runs without it.
cd "$(dirname "$0")/../../.." || exit 1
W="$HOME/.hermes/cache/scratch/w8"; LOCK="$W/gpu.lock"; OUT="$W/secrets"; BIN="$OUT/bin/combat_operation"; mkdir -p "$OUT/bin"
kind=$1; shift
mkdir -p "$OUT"
cp target/debug/combat_operation "$BIN" || exit 1
got=
for _ in $(seq 170); do
  if mkdir "$LOCK" 2>/dev/null; then got=1; break; fi
  if [ -n "$(find "$LOCK" -maxdepth 0 -mmin +6 2>/dev/null)" ] && ! pgrep -x combat_operation >/dev/null; then rmdir "$LOCK" 2>/dev/null; fi
  sleep 3
done
[ -n "$got" ] || { echo "lock busy, nothing was run"; exit 1; }
trap 'rmdir "$LOCK" 2>/dev/null' EXIT
for id in "$@"; do
  sc="secret8_m$id"; [ "$kind" = take ] && sc="secret8_take_m$id"; [ "$kind" = clue ] && sc="secret8_clue_m$id"
  dir="$OUT/${kind}_m$id"; rm -rf "$dir"
  key="$id"; [ "$kind" = clue ] && key="clue_$id"
  at=$(awk -v i="$key" '$1 == i { print $2 }' "$W/secret_spawns.txt")
  if [ "$kind" = take ]; then export CO_MISSION_TEST_DEBRIEF="${DEBRIEF:-18}"; fi
  CO_AI_PASSIVE=1 CO_LIGHT_SPAWN="$at" "$BIN" --scenario "$sc" --shots "$dir" --width "${WIDTH:-960}" --height "${HEIGHT:-540}" >"$OUT/${kind}_m$id.log" 2>&1
  echo "M$id $(grep -ac SUMMARY "$OUT/${kind}_m$id.log") summary, $(ls "$dir"/*.png 2>/dev/null | wc -l | tr -d ' ') pictures $(grep -a panicked "$OUT/${kind}_m$id.log" | cut -c1-200)"
done
