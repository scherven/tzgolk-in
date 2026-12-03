#!/bin/bash
# Generate a frozen benchmark dataset (IMPROVEMENT-PLAN.md §2): a training set
# and a disjoint test set, played by one fixed agent with a frozen copy of the
# selfplay binary.  Resumable: rerunning the same command plays only the games
# still missing (selfplay counts what each directory already holds).
#
#   nohup tools/make_bench.sh d_roll_v1 'mcts:200:rollout' 20000 2000 0.25 > /dev/null 2>&1 &
#   nohup tools/make_bench.sh d_roll_core_v1 'mcts:200:rollout,fastdet=1' 20000 2000 0.25 core > /dev/null 2>&1 &
#
# The 6th argument is the card sets (default all), as selfplay --sets.
#
# Writes data/bench/NAME/{train,test}/ and data/bench/NAME/manifest.json
# (commit, binary sha256, exact arguments). Every game's seed is in its records.
set -eu
NAME="$1"; AGENT="$2"; TRAIN="$3"; TEST="$4"; FULL="${5:-0.25}"; SETS="${6:-all}"
THREADS="${THREADS:-12}"
cd "$(dirname "$0")/.."
D="data/bench/$NAME"
mkdir -p "$D"
LOG="$D/make.log"
if [ ! -x "$D/selfplay" ]; then
  cp "${CARGO_TARGET_DIR:-target}/release/selfplay" "$D/selfplay"
fi
SHA=$(shasum -a 256 "$D/selfplay" | cut -d' ' -f1)
COMMON=(--agent "$AGENT" --players 4 --sets "$SETS" --full-prob "$FULL" --threads "$THREADS")
if [ ! -e "$D/manifest.json" ]; then
  cat > "$D/manifest.json" <<EOF
{"name": "$NAME", "agent": "$AGENT", "players": 4, "sets": "$SETS", "full_prob": $FULL,
 "train_games": $TRAIN, "test_games": $TEST, "train_seed": 101, "test_seed": 202,
 "commit": "$(git rev-parse HEAD)", "dirty": "$(git status --porcelain -- src | wc -l | tr -d ' ') files in src",
 "selfplay_sha256": "$SHA", "created": "$(date '+%F %T')"}
EOF
fi
echo "$(date '+%F %T') start $NAME" >> "$LOG"
"$D/selfplay" --out "$D/test" --games "$TEST" --seed 202 "${COMMON[@]}" >> "$LOG" 2>&1
"$D/selfplay" --out "$D/train" --games "$TRAIN" --seed 101 "${COMMON[@]}" >> "$LOG" 2>&1
echo "$(date '+%F %T') done $NAME" >> "$LOG"
touch "$D/DONE"
