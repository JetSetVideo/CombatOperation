#!/bin/bash
# After `shoot.sh look` and `take` of all levels: one row per level, clue | closed | open | card, into this folder.
here="$(cd "$(dirname "$0")" && pwd)"
cd "$HOME/.hermes/cache/scratch/w8/secrets" || exit 1
row() { # level: picture of the card = the last one before the debrief with the find on the score
  local n
  n=$(python3 - "$1" <<'P'
import json, sys
rows = [json.loads(x)["counters"] for x in open(f"take_m{sys.argv[1]}/metrics.jsonl")]
print(next(i for i, c in enumerate(rows) if c.get("secret8_found")) + 2)
P
)
  ls "look_m$1"/001*.png "look_m$1"/002*.png "look_m$1"/006*.png "take_m$1/$(printf %03d "$n")"*.png
}
for part in "a 1 2 3" "b 4 5 6" "c 7 8 9" "d 10 11 0"; do
  set -- $part; name=$1; shift; files=()
  for m in "$@"; do while read -r x; do files+=("$x"); done < <(row "$m"); done
  uv run -q --with pillow python3 "$here/sheet.py" "$here/proof_$name.jpg" 4 800 "${files[@]}"
done
ls -la "$here"/*.jpg
