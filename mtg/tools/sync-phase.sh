#!/bin/bash
# Pull phase-rs main into our phase branch (tzgolk/base in phase.nosync),
# then regenerate phase's card data, append new rules tokens
# (room/rules-tokens.txt), and rebuild the room and the AI layers.
#
#   tools/sync-phase.sh             fetch, merge, regenerate, rebuild
#   tools/sync-phase.sh --no-regen  fetch and merge only
#
# Stops on a merge conflict (the merge is aborted; resolve by hand). Fix
# branches (tzgolk/fix-*) are not touched: they get base merged in when they
# are merged back. Running training runs are unaffected: ppo.py copies the
# binary into the run directory.
set -euo pipefail
MTG="$(cd "$(dirname "$0")/.." && pwd)"
PH="$MTG/phase.nosync"
cd "$PH"
if [ "$(git branch --show-current)" != tzgolk/base ]; then
  echo "phase.nosync is on $(git branch --show-current), not tzgolk/base; not merging" >&2
  exit 1
fi
if ! git diff --quiet -- . ':!crates/phase-ast/data/mtgjson-vintage' || ! git diff --cached --quiet; then
  echo "phase.nosync has uncommitted changes; commit them first" >&2
  exit 1
fi
git fetch -q origin main
new=$(git rev-list --count tzgolk/base..origin/main)
echo "phase main: $new new commits ($(git log -1 --format='%h %cs' origin/main))"
if [ "$new" -gt 0 ]; then
  if ! git merge --no-edit -q origin/main; then
    git merge --abort
    echo "merge conflict with origin/main; aborted, resolve by hand" >&2
    exit 2
  fi
fi
for b in $(git for-each-ref --format='%(refname:short)' 'refs/heads/tzgolk/fix-*'); do
  echo "  $b: $(git rev-list --count "$b"..tzgolk/base) base commits not in it, $(git rev-list --count tzgolk/base.."$b") of its own"
done
if [ "${1:-}" = --no-regen ]; then
  exit 0
fi
# mtg/.cargo/config.toml sends every build under mtg/ (phase included) to
# mtg/target.nosync; phase's script runs its tools from $CARGO_TARGET_DIR (or
# phase's own target/), so name it, or stale tools write the card data.
CARGO_TARGET_DIR="$MTG/target.nosync" ./scripts/gen-card-data.sh
cd "$MTG"
cargo build --release -p mtg-room -p mtg-ai
# New mechanics / parser structure: append their rules tokens (append-only, so
# card vectors of trained nets keep their layout), then rebuild to embed them.
out=$(target.nosync/release/mtg-cards tokens --append room/rules-tokens.txt)
echo "$out"
case "$out" in *": 0 appended"*) ;; *) cargo build --release -p mtg-room -p mtg-ai ;; esac
target.nosync/release/room format --format set:M10 | head -1
