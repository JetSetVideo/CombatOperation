#!/bin/bash
# shoot.sh <out> <id>...  : several levels in one lock hold, with a copy of the binary
cd "$(dirname "$0")/../../.." || exit 1
out=$1; shift
S=$HOME/.hermes/cache/scratch/w8; L=$S/gpu.lock; B=$S/frame_bin; cp target/debug/combat_operation "$B"
for _ in $(seq 100); do mkdir "$L" 2>/dev/null && break
 if [ -n "$(find "$L" -maxdepth 0 -mmin +6 2>/dev/null)" ] && ! pgrep -x combat_operation >/dev/null; then rmdir "$L"; fi; sleep 5; done
[ -d "$L" ] || exit 1
trap 'rmdir "$L"' EXIT
for id in "$@"; do
 rm -rf "$out/m$id"; mkdir -p "$out/m$id"
 CO_AI_PASSIVE=1 "$B" --scenario frame8_m$id --mission $id --shots "$out/m$id" --width 960 --height 540 --no-hud > "$S/frame_$id.log" 2>&1
 echo "m$id rc $? $(grep -aoE 'panicked.{0,200}' "$S/frame_$id.log" | head -1) $(grep -ac SUMMARY "$S/frame_$id.log")"
done
