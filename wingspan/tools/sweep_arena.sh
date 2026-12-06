#!/bin/bash
# Arena every finished arm of a size sweep against a reference net, twice:
# with the playout blend (mix=0.5, as played) and without it (mix=0, net value only).
#
#   tools/sweep_arena.sh SWEEP_DIR REF.safetensors BIN_DIR [blocks]
#
# Resumable: arena resumes from its jsonl; a finished arena (.json) is skipped.
set -euo pipefail
cd "$(dirname "$0")/.."
SW=$1; REF=$2; BIN=$3; BLOCKS=${4:-100}
O="greedy3=0,blas=1,fastdet=1"
for d in "$SW"/*/; do
  arm=$(basename "$d"); n="$d/net.safetensors"
  [ -e "$n" ] || continue
  for m in 0.5 0; do
    out="$d/arena-mix$m"
    [ -e "$out.json" ] && continue
    mx=$([ "$m" = 0 ] && echo "" || echo ",mix=$m")
    "$BIN/arena" --candidate "mcts:200:$PWD/$n$mx,$O" --baseline "mcts:200:$REF$mx,$O" \
      --blocks "$BLOCKS" --players 2 --sets core --threads 10 --seed 31 --beta 0.3 --temp 8.0 \
      --out "$out.jsonl" > "$out.log" 2>&1
    python3 - "$out.log" "$out.json" <<'EOF'
import json, sys
t = open(sys.argv[1]).read()
j = json.loads(t[t.index("{"):])
json.dump(j, open(sys.argv[2], "w"), indent=1)
print(sys.argv[2], "win", j["win_share"], "+-", round(j["win_share_ci95"], 3), "centred", j["centred_score"])
EOF
  done
done
