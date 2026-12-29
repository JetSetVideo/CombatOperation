#!/bin/bash
# on/off/on/off per level, no pictures, one lock hold per level. Writes one line per run.
cd "$(dirname "$0")/../../.." || exit 1
S=$HOME/.hermes/cache/scratch/w8; L=$S/gpu.lock; B=$S/frame_bin
for id in "$@"; do
 for _ in $(seq 100); do mkdir "$L" 2>/dev/null && break; sleep 5; done
 [ -d "$L" ] || exit 1
 for off in none F1,F2,F3 none F1,F2,F3; do
  rm -rf "$S/fc"; CO_W8_OFF=$off CO_AI_PASSIVE=1 "$B" --scenario frame8_cost --mission $id --width 960 --height 540 --no-hud > "$S/fc.log" 2>&1
  python3 - "$S/fc.log" "$id" "$off" <<'P'
import sys,re
t=open(sys.argv[1],errors='ignore').read()
def g(k):
    m=re.findall(r'"?%s"?\s*[:=]\s*\{?[^0-9-]{0,12}([0-9.]+)'%k,t); return m[-1][:7] if m else '-'
i=t.find('SUMMARY'); print('M'+sys.argv[2],sys.argv[3],'trim meshes',g('world_trim_meshes'),'tris',g('world_trim_tris'),'trim_ms',g('world_trim_ms'),'|',re.sub(r'\s+',' ',t[i:i+260]))
P
 done
 rmdir "$L"
done
